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

/// How the leaf of a ternary or switch expression leaves the flow: a normal
/// statement that continues with the next node, or a return that ends it.
#[derive(Clone, Copy)]
enum LeafStyle {
    Statement,
    Return,
}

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
            "return_statement" => self.build_return(node, pending),
            "throw_statement" => self.build_terminator(node, pending, FlowNodeKind::Throw),
            "expression_statement" => self.build_expression_statement(node, pending),
            "local_variable_declaration" => self.build_local_variable(node, pending),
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

    fn build_return(&mut self, node: Node<'_>, pending: Ports) -> Ports {
        if let Some(value) = first_named_child(node)
            && is_decision_kind(value.kind())
        {
            return self.build_decision(value, pending, "return ", LeafStyle::Return);
        }
        self.build_terminator(node, pending, FlowNodeKind::Return)
    }

    fn build_expression_statement(&mut self, node: Node<'_>, pending: Ports) -> Ports {
        if let Some(expr) = first_named_child(node) {
            if is_decision_kind(expr.kind()) {
                return self.build_decision(expr, pending, "", LeafStyle::Statement);
            }
            if expr.kind() == "assignment_expression"
                && let Some(right) = expr.child_by_field_name("right")
                && is_decision_kind(right.kind())
            {
                let target = self.describe(expr.child_by_field_name("left"));
                return self.build_decision(
                    right,
                    pending,
                    &format!("{target} = "),
                    LeafStyle::Statement,
                );
            }
        }
        self.build_simple(node, pending)
    }

    fn build_local_variable(&mut self, node: Node<'_>, pending: Ports) -> Ports {
        let mut cursor = node.walk();
        let declarators: Vec<Node<'_>> = node
            .children_by_field_name("declarator", &mut cursor)
            .collect();
        if let [declarator] = declarators.as_slice()
            && let Some(value) = declarator.child_by_field_name("value")
            && is_decision_kind(value.kind())
        {
            let type_text = self.describe(node.child_by_field_name("type"));
            let name = self.describe(declarator.child_by_field_name("name"));
            let prefix = if type_text.is_empty() {
                format!("{name} = ")
            } else {
                format!("{type_text} {name} = ")
            };
            return self.build_decision(value, pending, &prefix, LeafStyle::Statement);
        }
        self.build_simple(node, pending)
    }

    /// Build a value expression that contains a decision: a ternary or a
    /// switch expression. Every leaf is labelled with `prefix` plus the leaf
    /// expression, so `flag ? a : b` inside a return shows `return a` and
    /// `return b` as its two outcomes.
    fn build_decision(
        &mut self,
        expr: Node<'_>,
        pending: Ports,
        prefix: &str,
        style: LeafStyle,
    ) -> Ports {
        match expr.kind() {
            "ternary_expression" => self.build_ternary(expr, pending, prefix, style),
            "switch_expression" | "switch_statement" => {
                self.build_switch_expression(expr, pending, prefix, style)
            }
            _ => self.build_leaf(expr, pending, prefix, style),
        }
    }

    fn build_ternary(
        &mut self,
        node: Node<'_>,
        pending: Ports,
        prefix: &str,
        style: LeafStyle,
    ) -> Ports {
        let condition = strip_outer_parens(self.describe(node.child_by_field_name("condition")));
        let branch = self.add_node(
            &format!("{prefix}{condition} ?"),
            FlowNodeKind::Branch,
            node,
        );
        self.attach(&pending, branch);
        let mut ports = Vec::new();
        match node.child_by_field_name("consequence") {
            Some(consequence) => ports.extend(self.build_decision(
                consequence,
                vec![(branch, Some("true".to_string()))],
                prefix,
                style,
            )),
            None => ports.push((branch, Some("true".to_string()))),
        }
        match node.child_by_field_name("alternative") {
            Some(alternative) => ports.extend(self.build_decision(
                alternative,
                vec![(branch, Some("false".to_string()))],
                prefix,
                style,
            )),
            None => ports.push((branch, Some("false".to_string()))),
        }
        ports
    }

    fn build_leaf(
        &mut self,
        expr: Node<'_>,
        pending: Ports,
        prefix: &str,
        style: LeafStyle,
    ) -> Ports {
        let label = format!("{prefix}{}", collapse(self.text_of(expr)));
        match style {
            LeafStyle::Return => {
                let id = self.add_node(&label, FlowNodeKind::Return, expr);
                self.attach(&pending, id);
                self.edge(id, self.exit, None);
                Vec::new()
            }
            LeafStyle::Statement => {
                let id = self.add_node(&label, FlowNodeKind::Statement, expr);
                self.attach(&pending, id);
                vec![(id, None)]
            }
        }
    }

    /// A switch used as a value: each rule's value becomes a leaf labelled
    /// with `prefix` instead of a statement that falls through.
    fn build_switch_expression(
        &mut self,
        node: Node<'_>,
        pending: Ports,
        prefix: &str,
        style: LeafStyle,
    ) -> Ports {
        let subject = strip_outer_parens(self.describe(node.child_by_field_name("condition")));
        let switch_node = self.add_node(&format!("switch ({subject})"), FlowNodeKind::Switch, node);
        self.attach(&pending, switch_node);

        let mut ports = Vec::new();
        let mut has_default = false;
        if let Some(body) = node.child_by_field_name("body") {
            let mut cursor = body.walk();
            for group in body.children(&mut cursor) {
                if !matches!(group.kind(), "switch_block_statement_group" | "switch_rule") {
                    continue;
                }
                let mut labels = Vec::new();
                let mut parts = Vec::new();
                let mut group_cursor = group.walk();
                for part in group.children(&mut group_cursor) {
                    if part.kind() == "switch_label" {
                        labels.push(self.describe(Some(part)));
                    } else if part.is_named() && !is_comment(part.kind()) {
                        parts.push(part);
                    }
                }
                if labels.iter().any(|label| label.contains("default")) {
                    has_default = true;
                }
                let mut group_ports = vec![(switch_node, Some(labels.join(" ")))];
                for part in parts {
                    if part.kind() == "expression_statement" {
                        if let Some(value) = first_named_child(part) {
                            group_ports = self.build_decision(value, group_ports, prefix, style);
                            continue;
                        }
                    } else if part.kind() == "block" {
                        let mut block_cursor = part.walk();
                        for child in part.children(&mut block_cursor) {
                            if !child.is_named() || is_comment(child.kind()) {
                                continue;
                            }
                            if child.kind() == "yield_statement" {
                                if let Some(value) = first_named_child(child) {
                                    group_ports =
                                        self.build_decision(value, group_ports, prefix, style);
                                }
                            } else {
                                group_ports = self.build(child, group_ports);
                            }
                        }
                        continue;
                    }
                    group_ports = self.build(part, group_ports);
                }
                ports.extend(group_ports);
            }
        }
        if !has_default {
            ports.push((switch_node, Some("no match".to_string())));
        }
        ports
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

fn is_comment(kind: &str) -> bool {
    matches!(kind, "line_comment" | "block_comment")
}

fn is_decision_kind(kind: &str) -> bool {
    matches!(
        kind,
        "ternary_expression" | "switch_expression" | "switch_statement"
    )
}

fn first_named_child(node: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .find(|child| child.is_named() && !is_comment(child.kind()))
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

    fn labels_of(flow: &MethodFlow, kind: FlowNodeKind) -> Vec<String> {
        flow.nodes
            .iter()
            .filter(|node| node.kind == kind)
            .map(|node| node.label.clone())
            .collect()
    }

    #[test]
    fn ternary_in_a_return_is_a_branch_with_two_returns() {
        let source = r#"
class Main {
    String pick(boolean flag) {
        return flag ? "yes" : "no";
    }
}
"#;
        let flows = java_flows(source);
        let flow = &flows[0];
        let branches = labels_of(flow, FlowNodeKind::Branch);
        assert_eq!(branches, vec!["return flag ?".to_string()]);
        let returns = labels_of(flow, FlowNodeKind::Return);
        assert_eq!(
            returns,
            vec!["return \"yes\"".to_string(), "return \"no\"".to_string()]
        );

        let branch = flow
            .nodes
            .iter()
            .find(|node| node.kind == FlowNodeKind::Branch)
            .expect("branch node");
        let true_edge = edge_with_label(flow, "true");
        let false_edge = edge_with_label(flow, "false");
        assert_eq!(true_edge.len(), 1);
        assert_eq!(false_edge.len(), 1);
        assert_eq!(true_edge[0].from, branch.id);
        assert_eq!(false_edge[0].from, branch.id);
        assert_ne!(true_edge[0].to, false_edge[0].to);
        for (edge, label) in [(true_edge[0], "yes"), (false_edge[0], "no")] {
            assert!(flow.nodes.iter().any(|node| node.id == edge.to
                && node.kind == FlowNodeKind::Return
                && node.label == format!("return \"{label}\"")));
            assert!(
                flow.edges
                    .iter()
                    .any(|exit_edge| exit_edge.from == edge.to && exit_edge.to == 1),
                "each ternary return reaches the exit"
            );
        }
    }

    #[test]
    fn nested_ternary_in_a_local_variable_splits_into_branches() {
        let source = r#"
class Main {
    int grade(int score) {
        int result = score > 90 ? 1 : score > 50 ? 2 : 3;
        return result;
    }
}
"#;
        let flows = java_flows(source);
        let flow = &flows[0];
        let branches = labels_of(flow, FlowNodeKind::Branch);
        assert_eq!(
            branches,
            vec![
                "int result = score > 90 ?".to_string(),
                "int result = score > 50 ?".to_string(),
            ]
        );
        let statements = labels_of(flow, FlowNodeKind::Statement);
        for expected in ["int result = 1", "int result = 2", "int result = 3"] {
            assert!(
                statements.iter().any(|label| label == expected),
                "missing statement {expected:?} in {statements:?}"
            );
        }
        assert!(
            labels_of(flow, FlowNodeKind::Return)
                .iter()
                .any(|label| label == "return result"),
            "the return after the ternary stays a return node"
        );

        let outer = flow
            .nodes
            .iter()
            .find(|node| node.label == "int result = score > 90 ?")
            .expect("outer branch");
        let inner = flow
            .nodes
            .iter()
            .find(|node| node.label == "int result = score > 50 ?")
            .expect("inner branch");
        assert!(
            flow.edges.iter().any(|edge| edge.from == outer.id
                && edge.to == inner.id
                && edge.label.as_deref() == Some("false")),
            "outer false branch leads to the inner ternary: {:?}",
            flow.edges
        );
        // Every leaf assignment continues with the return statement.
        let return_id = flow
            .nodes
            .iter()
            .find(|node| node.label == "return result")
            .expect("return node")
            .id;
        for label in ["int result = 1", "int result = 2", "int result = 3"] {
            let id = flow
                .nodes
                .iter()
                .find(|node| node.label == label)
                .expect("leaf node")
                .id;
            assert!(
                flow.edges
                    .iter()
                    .any(|edge| edge.from == id && edge.to == return_id),
                "leaf {label:?} flows into the return"
            );
        }
    }

    #[test]
    fn arrow_switch_with_patterns_in_a_return_becomes_a_branch() {
        let source = r#"
class Main {
    String describe(Object value) {
        return switch (value) {
            case Integer i when i > 0 -> "positive";
            case Integer i -> "integer";
            case null -> "null";
            default -> "other";
        };
    }
}
"#;
        let flows = java_flows(source);
        let flow = &flows[0];
        let switch_node = flow
            .nodes
            .iter()
            .find(|node| node.kind == FlowNodeKind::Switch)
            .unwrap_or_else(|| panic!("switch node in {:?}", flow.nodes));
        assert_eq!(switch_node.label, "switch (value)");

        let outgoing: Vec<&FlowEdge> = flow
            .edges
            .iter()
            .filter(|edge| edge.from == switch_node.id)
            .collect();
        let labels: Vec<&str> = outgoing
            .iter()
            .filter_map(|edge| edge.label.as_deref())
            .collect();
        for expected in [
            "case Integer i when i > 0",
            "case Integer i",
            "case null",
            "default",
        ] {
            assert!(
                labels.iter().any(|label| label.starts_with(expected)),
                "missing switch arm {expected:?} in {labels:?}"
            );
        }
        assert_eq!(outgoing.len(), 4, "one edge per arm: {outgoing:?}");
        assert!(
            !labels.contains(&"no match"),
            "a default arm covers every value"
        );

        let returns = labels_of(flow, FlowNodeKind::Return);
        for expected in [
            "return \"positive\"",
            "return \"integer\"",
            "return \"null\"",
            "return \"other\"",
        ] {
            assert!(
                returns.iter().any(|label| label == expected),
                "missing return {expected:?} in {returns:?}"
            );
        }
    }

    #[test]
    fn nullable_default_switch_expression_has_no_no_match_edge() {
        let source = r#"
class Main {
    String label(Object value) {
        return switch (value) {
            case String s -> "text";
            case null, default -> "other";
        };
    }
}
"#;
        let flows = java_flows(source);
        let flow = &flows[0];
        let switch_node = flow
            .nodes
            .iter()
            .find(|node| node.kind == FlowNodeKind::Switch)
            .expect("switch node");
        let labels: Vec<&str> = flow
            .edges
            .iter()
            .filter(|edge| edge.from == switch_node.id)
            .filter_map(|edge| edge.label.as_deref())
            .collect();
        assert!(labels.iter().any(|label| label.contains("case String s")));
        assert!(labels.iter().any(|label| label.contains("default")));
        assert!(
            !labels.contains(&"no match"),
            "case null, default covers the rest: {labels:?}"
        );
    }
}
