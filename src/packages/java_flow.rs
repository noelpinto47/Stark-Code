//! Control-flow graph derivation for Java methods.
//!
//! The graph is built directly from the tree-sitter syntax tree and is never
//! stored or edited by hand: every keystroke in the editor re-derives it.
//!
//! The builder walks statements while carrying a list of "open ports":
//! (node id, edge label) pairs that still need to be connected to whatever
//! executes next. Control-flow constructs connect their entry ports to a
//! header node, build their branches, and return the ports that survive at
//! the end. `break` and `continue` look up the innermost enclosing loop or
//! switch so their edges land on the right target.

use tree_sitter::Node;

use super::{FlowEdge, FlowNode, FlowNodeKind, MethodFlow};

const LABEL_LIMIT: usize = 42;

type Ports = Vec<(usize, Option<String>)>;

/// Derive one flow graph per method and constructor in `source`.
pub fn method_flows(grammar: &tree_sitter::Language, source: &str) -> Vec<MethodFlow> {
    let mut parser = tree_sitter::Parser::new();
    if parser.set_language(grammar).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(source, None) else {
        return Vec::new();
    };
    let mut flows = Vec::new();
    collect_methods(tree.root_node(), source, &mut flows);
    flows
}

fn collect_methods(node: Node<'_>, source: &str, flows: &mut Vec<MethodFlow>) {
    if matches!(
        node.kind(),
        "method_declaration" | "constructor_declaration" | "compact_constructor_declaration"
    ) {
        if let Some(flow) = build_method(node, source) {
            flows.push(flow);
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_methods(child, source, flows);
    }
}

fn build_method(node: Node<'_>, source: &str) -> Option<MethodFlow> {
    let body = node.child_by_field_name("body")?;
    let name = node
        .child_by_field_name("name")
        .and_then(|name| source.get(name.byte_range()))
        .map(str::to_string)
        .unwrap_or_else(|| "<anonymous>".to_string());
    let start_line = node.start_position().row + 1;
    let end_line = body.end_position().row + 1;

    let mut builder = FlowBuilder::new(source, start_line, end_line);
    let ports = builder.build(body, vec![(builder.entry, None)]);
    builder.finish(ports);

    Some(MethodFlow {
        name,
        line: start_line,
        nodes: builder.nodes,
        edges: builder.edges,
    })
}

/// Something `break` and `continue` can target. Switches have a break target
/// but no continue target.
struct BreakTarget {
    header: Option<usize>,
    break_ports: Ports,
}

struct FlowBuilder<'a> {
    source: &'a str,
    nodes: Vec<FlowNode>,
    edges: Vec<FlowEdge>,
    entry: usize,
    exit: usize,
    targets: Vec<BreakTarget>,
}

impl<'a> FlowBuilder<'a> {
    fn new(source: &'a str, entry_line: usize, exit_line: usize) -> Self {
        let nodes = vec![
            FlowNode {
                id: 0,
                label: "Start".to_string(),
                kind: FlowNodeKind::Entry,
                line: entry_line,
            },
            FlowNode {
                id: 1,
                label: "End".to_string(),
                kind: FlowNodeKind::Exit,
                line: exit_line,
            },
        ];
        Self {
            source,
            nodes,
            edges: Vec::new(),
            entry: 0,
            exit: 1,
            targets: Vec::new(),
        }
    }

    fn add_node(&mut self, label: &str, kind: FlowNodeKind, node: Node<'_>) -> usize {
        let id = self.nodes.len();
        self.nodes.push(FlowNode {
            id,
            label: truncate(label, LABEL_LIMIT),
            kind,
            line: node.start_position().row + 1,
        });
        id
    }

    fn edge(&mut self, from: usize, to: usize, label: Option<&str>) {
        if self
            .edges
            .iter()
            .any(|edge| edge.from == from && edge.to == to && edge.label.as_deref() == label)
        {
            return;
        }
        self.edges.push(FlowEdge {
            from,
            to,
            label: label.map(str::to_string),
        });
    }

    fn attach(&mut self, ports: &Ports, to: usize) {
        for (from, label) in ports {
            self.edge(*from, to, label.as_deref());
        }
    }

    fn text_of(&self, node: Node<'_>) -> &'a str {
        self.source.get(node.byte_range()).unwrap_or("")
    }

    fn describe(&self, node: Option<Node<'_>>) -> String {
        node.map(|node| collapse(self.text_of(node)))
            .unwrap_or_default()
    }

    fn finish(&mut self, ports: Ports) {
        for (from, label) in ports {
            self.edge(from, self.exit, label.as_deref());
        }
    }

    /// Build control flow for `node` given the ports waiting to enter it and
    /// return the ports that fall out of its end.
    fn build(&mut self, node: Node<'_>, pending: Ports) -> Ports {
        match node.kind() {
            "block" | "constructor_body" => self.build_sequence(node, pending),
            "if_statement" => self.build_if(node, pending),
            "while_statement" => self.build_while(node, pending),
            "for_statement" => self.build_for(node, pending),
            "enhanced_for_statement" => self.build_enhanced_for(node, pending),
            "do_statement" => self.build_do(node, pending),
            "switch_expression" | "switch_statement" => self.build_switch(node, pending),
            "try_statement" | "try_with_resources_statement" => self.build_try(node, pending),
            "return_statement" => self.build_terminator(node, pending, FlowNodeKind::Return),
            "throw_statement" => self.build_terminator(node, pending, FlowNodeKind::Throw),
            "break_statement" => {
                let id = self.add_node("break", FlowNodeKind::Statement, node);
                self.attach(&pending, id);
                if let Some(target) = self.targets.last_mut() {
                    target.break_ports.push((id, None));
                } else {
                    self.edge(id, self.exit, None);
                }
                Vec::new()
            }
            "continue_statement" => {
                let id = self.add_node("continue", FlowNodeKind::Statement, node);
                self.attach(&pending, id);
                let header = self.targets.iter().rev().find_map(|target| target.header);
                match header {
                    Some(header) => self.edge(id, header, None),
                    None => self.edge(id, self.exit, None),
                }
                Vec::new()
            }
            "labeled_statement" => {
                let mut cursor = node.walk();
                let inner = node
                    .children(&mut cursor)
                    .filter(|child| child.is_named())
                    .last();
                match inner {
                    Some(inner) => self.build(inner, pending),
                    None => self.build_simple(node, pending),
                }
            }
            _ => self.build_simple(node, pending),
        }
    }

    fn build_sequence(&mut self, block: Node<'_>, mut pending: Ports) -> Ports {
        let mut cursor = block.walk();
        for child in block.children(&mut cursor) {
            if !child.is_named() {
                continue;
            }
            pending = self.build(child, pending);
        }
        pending
    }

    fn build_simple(&mut self, node: Node<'_>, pending: Ports) -> Ports {
        let label = collapse(self.text_of(node));
        let id = self.add_node(&label, FlowNodeKind::Statement, node);
        self.attach(&pending, id);
        vec![(id, None)]
    }

    fn build_terminator(&mut self, node: Node<'_>, pending: Ports, kind: FlowNodeKind) -> Ports {
        let label = collapse(self.text_of(node));
        let label = label.trim_end_matches(';');
        let id = self.add_node(label, kind, node);
        self.attach(&pending, id);
        self.edge(id, self.exit, None);
        Vec::new()
    }

    fn build_if(&mut self, node: Node<'_>, pending: Ports) -> Ports {
        let condition = self.describe(node.child_by_field_name("condition"));
        let branch = self.add_node(
            &format!("if ({})", strip_outer_parens(condition)),
            FlowNodeKind::Branch,
            node,
        );
        self.attach(&pending, branch);

        let mut ports = Vec::new();
        match node.child_by_field_name("consequence") {
            Some(consequence) => {
                ports.extend(self.build(consequence, vec![(branch, Some("true".to_string()))]))
            }
            None => ports.push((branch, Some("true".to_string()))),
        }
        match node.child_by_field_name("alternative") {
            Some(alternative) => {
                ports.extend(self.build(alternative, vec![(branch, Some("false".to_string()))]))
            }
            None => ports.push((branch, Some("false".to_string()))),
        }
        ports
    }

    fn build_while(&mut self, node: Node<'_>, pending: Ports) -> Ports {
        let condition = strip_outer_parens(self.describe(node.child_by_field_name("condition")));
        self.build_loop(
            node,
            &format!("while ({condition})"),
            node.child_by_field_name("body"),
            pending,
        )
    }

    fn build_for(&mut self, node: Node<'_>, pending: Ports) -> Ports {
        let init = self.describe(node.child_by_field_name("init"));
        let condition = self.describe(node.child_by_field_name("condition"));
        let update = self.describe(node.child_by_field_name("update"));
        self.build_loop(
            node,
            &format!("for ({init}; {condition}; {update})"),
            node.child_by_field_name("body"),
            pending,
        )
    }

    fn build_enhanced_for(&mut self, node: Node<'_>, pending: Ports) -> Ports {
        let name = self.describe(node.child_by_field_name("name"));
        let value = self.describe(node.child_by_field_name("value"));
        self.build_loop(
            node,
            &format!("for ({name} : {value})"),
            node.child_by_field_name("body"),
            pending,
        )
    }

    fn build_do(&mut self, node: Node<'_>, pending: Ports) -> Ports {
        let condition = strip_outer_parens(self.describe(node.child_by_field_name("condition")));
        self.build_loop(
            node,
            &format!("do / while ({condition})"),
            node.child_by_field_name("body"),
            pending,
        )
    }

    fn build_loop(
        &mut self,
        node: Node<'_>,
        header_label: &str,
        body: Option<Node<'_>>,
        pending: Ports,
    ) -> Ports {
        let header = self.add_node(header_label, FlowNodeKind::Loop, node);
        self.attach(&pending, header);
        self.targets.push(BreakTarget {
            header: Some(header),
            break_ports: Vec::new(),
        });
        let ports = match body {
            Some(body) => self.build(body, vec![(header, Some("true".to_string()))]),
            None => Vec::new(),
        };
        let target = self.targets.pop().expect("loop target was pushed");
        // Back edges return to the loop header without carrying branch labels.
        for (from, _) in &ports {
            self.edge(*from, header, None);
        }
        let mut exits = vec![(header, Some("false".to_string()))];
        exits.extend(target.break_ports);
        exits
    }

    fn build_switch(&mut self, node: Node<'_>, pending: Ports) -> Ports {
        let subject = self.describe(node.child_by_field_name("condition"));
        let switch_node = self.add_node(&format!("switch ({subject})"), FlowNodeKind::Switch, node);
        self.attach(&pending, switch_node);
        self.targets.push(BreakTarget {
            header: None,
            break_ports: Vec::new(),
        });

        let mut ports = Vec::new();
        let mut has_default = false;
        if let Some(body) = node.child_by_field_name("body") {
            let mut cursor = body.walk();
            for group in body.children(&mut cursor) {
                if !matches!(group.kind(), "switch_block_statement_group" | "switch_rule") {
                    continue;
                }
                let mut labels = Vec::new();
                let mut statements = Vec::new();
                let mut group_cursor = group.walk();
                for part in group.children(&mut group_cursor) {
                    if part.kind() == "switch_label" {
                        labels.push(self.describe(Some(part)));
                    } else if part.is_named() {
                        statements.push(part);
                    }
                }
                if labels.iter().any(|label| label.contains("default")) {
                    has_default = true;
                }
                let label = labels.join(" ");
                let mut group_ports = vec![(switch_node, Some(label))];
                for statement in statements {
                    group_ports = self.build(statement, group_ports);
                }
                ports.extend(group_ports);
            }
        }

        let target = self.targets.pop().expect("switch target was pushed");
        ports.extend(target.break_ports);
        if !has_default {
            ports.push((switch_node, Some("no match".to_string())));
        }
        ports
    }

    fn build_try(&mut self, node: Node<'_>, pending: Ports) -> Ports {
        let try_node = self.add_node("try", FlowNodeKind::Try, node);
        self.attach(&pending, try_node);

        let mut ports = Vec::new();
        let mut catch_ports = Vec::new();
        let mut finally_block = None;
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "block" => ports = self.build(child, vec![(try_node, None)]),
                "catch_clause" => {
                    let label = self.catch_label(child);
                    let mut catch_cursor = child.walk();
                    let block = child
                        .children(&mut catch_cursor)
                        .find(|part| part.kind() == "block");
                    if let Some(block) = block {
                        catch_ports.extend(self.build(block, vec![(try_node, Some(label))]));
                    }
                }
                "finally_clause" => {
                    let mut finally_cursor = child.walk();
                    finally_block = child
                        .children(&mut finally_cursor)
                        .find(|part| part.kind() == "block");
                }
                _ => {}
            }
        }

        let mut combined = ports;
        combined.extend(catch_ports);
        match finally_block {
            Some(block) => self.build(block, combined),
            None => {
                if combined.is_empty() {
                    vec![(try_node, None)]
                } else {
                    combined
                }
            }
        }
    }

    fn catch_label(&self, clause: Node<'_>) -> String {
        let mut cursor = clause.walk();
        let parameter = clause
            .children(&mut cursor)
            .find(|part| part.kind() == "catch_formal_parameter");
        match parameter {
            Some(parameter) => format!("catch {}", collapse(self.text_of(parameter))),
            None => "catch".to_string(),
        }
    }
}

/// Drops one pair of parentheses that wraps the whole expression, so a
/// condition read from `(n > 0)` is not labelled `((n > 0))`.
fn strip_outer_parens(text: String) -> String {
    let bytes = text.as_bytes();
    if bytes.len() < 2 || bytes[0] != b'(' || bytes[bytes.len() - 1] != b')' {
        return text;
    }
    let mut depth = 0i32;
    for (index, byte) in bytes.iter().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 && index != bytes.len() - 1 {
                    return text;
                }
            }
            _ => {}
        }
    }
    text[1..text.len() - 1].to_string()
}

fn collapse(text: &str) -> String {
    let mut out = String::new();
    for word in text.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let mut out: String = text.chars().take(limit.saturating_sub(2)).collect();
    out.push_str("..");
    out
}

#[cfg(test)]
mod tests {
    use super::method_flows;
    use crate::packages::{FlowEdge, FlowNodeKind, MethodFlow};

    fn java_flows(source: &str) -> Vec<MethodFlow> {
        let grammar: tree_sitter::Language = tree_sitter_java::LANGUAGE.into();
        method_flows(&grammar, source)
    }

    fn node_kind(flow: &MethodFlow, id: usize) -> FlowNodeKind {
        flow.nodes
            .iter()
            .find(|node| node.id == id)
            .map(|node| node.kind)
            .expect("node exists")
    }

    fn edge_with_label<'a>(flow: &'a MethodFlow, label: &str) -> Vec<&'a FlowEdge> {
        flow.edges
            .iter()
            .filter(|edge| edge.label.as_deref() == Some(label))
            .collect()
    }

    #[test]
    fn derives_start_and_end_for_a_method_without_branches() {
        let source = r#"
class Main {
    void run() {
        int x = 1;
        System.out.println(x);
    }
}
"#;
        let flows = java_flows(source);
        assert_eq!(flows.len(), 1);
        let flow = &flows[0];
        assert_eq!(flow.name, "run");
        assert_eq!(flow.line, 3);
        assert_eq!(node_kind(flow, 0), FlowNodeKind::Entry);
        assert_eq!(node_kind(flow, 1), FlowNodeKind::Exit);
        let statements: Vec<usize> = flow
            .nodes
            .iter()
            .filter(|node| node.kind == FlowNodeKind::Statement)
            .map(|node| node.id)
            .collect();
        assert_eq!(statements.len(), 2, "one node per statement");
        let mut expected = vec![(0usize, statements[0])];
        expected.extend(statements.windows(2).map(|pair| (pair[0], pair[1])));
        expected.push((statements[1], 1));
        for (from, to) in expected {
            assert!(
                flow.edges
                    .iter()
                    .any(|edge| edge.from == from && edge.to == to),
                "missing edge {from} -> {to} in {:?}",
                flow.edges
            );
        }
    }

    #[test]
    fn if_else_produces_true_false_edges_that_rejoin() {
        let source = r#"
class Main {
    int classify(int n) {
        if (n > 0) {
            return 1;
        } else {
            return -1;
        }
    }
}
"#;
        let flows = java_flows(source);
        let flow = &flows[0];
        let branches = flow
            .nodes
            .iter()
            .find(|node| node.kind == FlowNodeKind::Branch)
            .expect("branch node");
        assert!(branches.label.contains("n > 0"), "{}", branches.label);

        let true_edges = edge_with_label(flow, "true");
        let false_edges = edge_with_label(flow, "false");
        assert_eq!(true_edges.len(), 1);
        assert_eq!(false_edges.len(), 1);
        assert_eq!(true_edges[0].from, branches.id);
        assert_eq!(false_edges[0].from, branches.id);
        assert_ne!(true_edges[0].to, false_edges[0].to);

        let returns = flow
            .nodes
            .iter()
            .filter(|node| node.kind == FlowNodeKind::Return)
            .count();
        assert_eq!(returns, 2);
        assert_eq!(edge_with_label(flow, "true").len(), 1);
        // Both returns leave the method.
        for node in flow.nodes.iter().filter(|n| n.kind == FlowNodeKind::Return) {
            assert!(
                flow.edges
                    .iter()
                    .any(|edge| edge.from == node.id && edge.to == 1)
            );
        }
    }

    #[test]
    fn while_loop_has_a_back_edge_and_a_false_exit() {
        let source = r#"
class Main {
    void countdown(int n) {
        while (n > 0) {
            n--;
        }
        System.out.println(n);
    }
}
"#;
        let flows = java_flows(source);
        let flow = &flows[0];
        let header = flow
            .nodes
            .iter()
            .find(|node| node.kind == FlowNodeKind::Loop)
            .expect("loop header");
        assert!(
            header.label.starts_with("while (n > 0)"),
            "{}",
            header.label
        );

        let back_edges = flow
            .edges
            .iter()
            .filter(|edge| edge.to == header.id && edge.from != 0)
            .count();
        assert_eq!(back_edges, 1, "one back edge into the loop header");
        let false_exits = edge_with_label(flow, "false");
        assert_eq!(false_exits.len(), 1);
        assert_eq!(false_exits[0].from, header.id);
    }

    #[test]
    fn break_jumps_past_the_loop_and_continue_targets_the_header() {
        let source = r#"
class Main {
    void scan(int[] values) {
        for (int i = 0; i < values.length; i++) {
            if (values[i] < 0) {
                break;
            }
            if (values[i] == 0) {
                continue;
            }
            System.out.println(values[i]);
        }
        System.out.println("done");
    }
}
"#;
        let flows = java_flows(source);
        let flow = &flows[0];
        let header = flow
            .nodes
            .iter()
            .find(|node| node.kind == FlowNodeKind::Loop)
            .expect("loop header");
        let break_node = flow
            .nodes
            .iter()
            .find(|node| node.label == "break")
            .expect("break node");
        let continue_node = flow
            .nodes
            .iter()
            .find(|node| node.label == "continue")
            .expect("continue node");

        let continue_edge = flow
            .edges
            .iter()
            .find(|edge| edge.from == continue_node.id)
            .expect("continue has an outgoing edge");
        assert_eq!(continue_edge.to, header.id);

        let break_edge = flow
            .edges
            .iter()
            .find(|edge| edge.from == break_node.id)
            .expect("break has an outgoing edge");
        assert!(break_edge.to > header.id, "break lands after the loop");
        assert!(
            flow.edges.iter().any(|edge| edge.from == break_edge.to),
            "execution continues after the loop"
        );
    }

    #[test]
    fn switch_groups_throw_and_constructors_are_represented() {
        let source = r#"
class Main {
    Main(int value) {
        if (value < 0) {
            throw new IllegalArgumentException();
        }
    }

    String name(int value) {
        switch (value) {
            case 1:
                return "one";
            case 2:
                return "two";
            default:
                return "many";
        }
    }
}
"#;
        let flows = java_flows(source);
        assert_eq!(flows.len(), 2);
        assert_eq!(flows[0].name, "Main");
        assert_eq!(flows[1].name, "name");

        let constructor = &flows[0];
        assert_eq!(
            constructor
                .nodes
                .iter()
                .filter(|node| node.kind == FlowNodeKind::Throw)
                .count(),
            1
        );

        let name = &flows[1];
        let switch_node = name
            .nodes
            .iter()
            .find(|node| node.kind == FlowNodeKind::Switch)
            .expect("switch node");
        let labelled_edges = name
            .edges
            .iter()
            .filter(|edge| edge.from == switch_node.id && edge.label.is_some())
            .count();
        assert_eq!(
            labelled_edges, 3,
            "one edge per case group: {:?}",
            name.edges
        );
    }
}
