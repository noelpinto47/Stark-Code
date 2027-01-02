//! Logic Graph panel: draws the derived control-flow graph of the selected
//! method in the active file. The graph is computed from the syntax tree on
//! every edit and never stored, so it can only show what the code contains.

use iced::{
    Background, Border, Color, Font, Length, Point, Rectangle, Shadow, Size, Vector, alignment,
    widget::{button, canvas, column, container, row, scrollable, text},
};

use crate::{
    app::{message::Message, state::AppState},
    packages::{FlowEdge, FlowNodeKind, MethodFlow},
    theme,
};

const PANEL_BG: Color = theme::SURFACE;
const NODE_WIDTH: f32 = 172.0;
const NODE_HEIGHT: f32 = 30.0;
const COLUMN_GAP: f32 = 42.0;
const ROW_GAP: f32 = 22.0;
const MARGIN: f32 = 16.0;
const NODE_FILL: Color = Color::from_rgb8(28, 31, 40);
const NODE_BORDER: Color = Color::from_rgb8(74, 80, 96);
const EDGE_COLOR: Color = Color::from_rgb8(120, 128, 146);
const BACK_EDGE_COLOR: Color = Color::from_rgb8(104, 160, 214);
const BACK_EDGE_DROP: f32 = 26.0;
const BACK_EDGE_LANE: f32 = 11.0;
const EDGE_LABEL_COLOR: Color = theme::ACCENT;
const DANGER: Color = Color::from_rgb8(206, 96, 88);
const CODE_FONT: Font = Font::with_name("Source Code Pro");

pub fn view(app: &AppState) -> iced::Element<'_, Message> {
    if app.method_flows.is_empty() {
        return container(
            column![
                text("No logic graph yet").size(13).color(theme::TEXT),
                text("Open a Java file with methods to derive its control flow.")
                    .size(11)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(4),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(|_theme| container::Style {
            background: Some(Background::Color(PANEL_BG)),
            ..Default::default()
        })
        .into();
    }

    let selected = app
        .selected_flow_method
        .min(app.method_flows.len().saturating_sub(1));
    let flow = &app.method_flows[selected];

    let mut selector = row![].spacing(4).align_y(alignment::Vertical::Center);
    for (index, method) in app.method_flows.iter().enumerate() {
        let active = index == selected;
        selector = selector.push(method_button(index, method, active));
    }
    let selector = scrollable(selector)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ))
        .width(Length::Fill);

    let chart = ChartLayout::compute(flow);
    let width = chart.width;
    let height = chart.height;
    let canvas = canvas::Canvas::new(FlowChart {
        flow: flow.clone(),
        layout: chart,
    })
    .width(Length::Fixed(width))
    .height(Length::Fixed(height));

    let body = scrollable(canvas)
        .direction(scrollable::Direction::Both {
            vertical: scrollable::Scrollbar::new().width(6).scroller_width(6),
            horizontal: scrollable::Scrollbar::new().width(6).scroller_width(6),
        })
        .width(Length::Fill)
        .height(Length::Fill);

    container(column![
        container(selector)
            .width(Length::Fill)
            .height(Length::Fixed(30.0))
            .padding([4, 10])
            .style(|_theme| container::Style {
                background: Some(Background::Color(PANEL_BG)),
                border: Border {
                    width: 0.0,
                    radius: 0.0.into(),
                    color: Color::TRANSPARENT,
                },
                ..Default::default()
            }),
        body,
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_theme| container::Style {
        background: Some(Background::Color(PANEL_BG)),
        ..Default::default()
    })
    .into()
}

fn method_button<'a>(
    index: usize,
    flow: &'a MethodFlow,
    active: bool,
) -> button::Button<'a, Message> {
    button(
        text(format!("{} :{}", flow.name, flow.line))
            .size(11)
            .color(if active {
                theme::TEXT
            } else {
                theme::TEXT_MUTED
            }),
    )
    .on_press(Message::SelectFlowMethod(index))
    .padding([4, 8])
    .style(move |_theme, status| button::Style {
        background: Some(Background::Color(if active {
            Color::from_rgb8(44, 47, 58)
        } else if status == button::Status::Hovered {
            Color::from_rgb8(38, 41, 50)
        } else {
            PANEL_BG
        })),
        text_color: if active {
            theme::TEXT
        } else {
            theme::TEXT_MUTED
        },
        border: Border {
            width: 1.0,
            radius: 4.0.into(),
            color: if active {
                theme::ACCENT
            } else {
                Color::from_rgb8(52, 55, 66)
            },
        },
        shadow: Shadow::default(),
        snap: false,
    })
}

/// Positions of every node, laid out left-to-right by layer (longest path
/// from the entry over forward edges) and top-to-bottom within a layer.
struct ChartLayout {
    positions: Vec<Point>,
    width: f32,
    height: f32,
}

impl ChartLayout {
    fn compute(flow: &MethodFlow) -> Self {
        let count = flow.nodes.len();
        let mut layers = vec![0usize; count];
        // Nodes are created in source order and forward edges always go from a
        // lower id to a higher one, except edges into the pre-created exit
        // node. That makes a single ascending pass over the ids enough to get
        // the longest-path layer of each node. Back edges (loops) are ignored
        // for layout because they point to an earlier layer.
        for from in 0..count {
            for edge in flow.edges.iter().filter(|edge| edge.from == from) {
                if edge.to < count && is_forward_edge(flow, edge) {
                    let candidate = layers[from] + 1;
                    if layers[edge.to] < candidate {
                        layers[edge.to] = candidate;
                    }
                }
            }
        }

        let mut rows: Vec<Vec<usize>> =
            vec![Vec::new(); layers.iter().copied().max().unwrap_or(0) + 1];
        for (id, layer) in layers.iter().enumerate() {
            rows[*layer].push(id);
        }

        let mut positions = vec![Point::ORIGIN; count];
        let mut max_rows = 0;
        for (layer, ids) in rows.iter().enumerate() {
            max_rows = max_rows.max(ids.len());
            for (slot, id) in ids.iter().enumerate() {
                positions[*id] = Point::new(
                    MARGIN + layer as f32 * (NODE_WIDTH + COLUMN_GAP),
                    MARGIN + slot as f32 * (NODE_HEIGHT + ROW_GAP),
                );
            }
        }

        let columns = rows.len();
        let width = MARGIN * 2.0
            + columns as f32 * NODE_WIDTH
            + columns.saturating_sub(1) as f32 * COLUMN_GAP;
        let mut height = MARGIN * 2.0
            + max_rows as f32 * NODE_HEIGHT
            + max_rows.saturating_sub(1) as f32 * ROW_GAP;
        // Loop back edges curve below the last row, so reserve room for the
        // deepest lane plus a little space for its label.
        let back_edges = flow
            .edges
            .iter()
            .filter(|edge| !is_forward_edge(flow, edge) && edge.from < count && edge.to < count)
            .count();
        if back_edges > 0 {
            height += BACK_EDGE_DROP + (back_edges as f32 - 1.0) * BACK_EDGE_LANE + 16.0;
        }
        Self {
            positions,
            width: width.max(240.0),
            height: height.max(96.0),
        }
    }
}

struct FlowChart {
    flow: MethodFlow,
    layout: ChartLayout,
}

impl canvas::Program<Message> for FlowChart {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let cache = canvas::Cache::new();
        vec![cache.draw(renderer, bounds.size(), |frame| {
            let positions = &self.layout.positions;
            let center = |id: usize| -> Point {
                let top_left = positions.get(id).copied().unwrap_or(Point::ORIGIN);
                Point::new(
                    top_left.x + NODE_WIDTH / 2.0,
                    top_left.y + NODE_HEIGHT / 2.0,
                )
            };

            let mut back_lane = 0usize;
            for edge in &self.flow.edges {
                let Some(from) = positions.get(edge.from) else {
                    continue;
                };
                let Some(to) = positions.get(edge.to) else {
                    continue;
                };
                if is_forward_edge(&self.flow, edge) {
                    let start = Point::new(from.x + NODE_WIDTH, from.y + NODE_HEIGHT / 2.0);
                    let end = Point::new(to.x, to.y + NODE_HEIGHT / 2.0);
                    let path = canvas::Path::line(start, end);
                    frame.stroke(
                        &path,
                        canvas::Stroke::default()
                            .with_color(EDGE_COLOR)
                            .with_width(1.3),
                    );
                    draw_arrowhead(frame, start, end, EDGE_COLOR);
                    if let Some(label) = &edge.label {
                        let midpoint = Point::new((start.x + end.x) / 2.0, (start.y + end.y) / 2.0);
                        frame.fill_text(canvas::Text {
                            content: label.clone(),
                            position: Point::new(midpoint.x, midpoint.y - 7.0),
                            color: EDGE_LABEL_COLOR,
                            size: 9.0.into(),
                            font: CODE_FONT,
                            align_x: alignment::Horizontal::Center.into(),
                            align_y: alignment::Vertical::Bottom,
                            ..canvas::Text::default()
                        });
                    }
                    continue;
                }

                // Loop back edge: curve below the boxes from the source back
                // into the bottom of the node that starts the loop.
                let (start, control_a, control_b, end) = back_edge_curve(*from, *to, back_lane);
                back_lane += 1;
                let path = canvas::Path::new(|builder| {
                    builder.move_to(start);
                    builder.bezier_curve_to(control_a, control_b, end);
                });
                frame.stroke(
                    &path,
                    canvas::Stroke::default()
                        .with_color(BACK_EDGE_COLOR)
                        .with_width(1.5),
                );
                draw_arrowhead(frame, control_b, end, BACK_EDGE_COLOR);
                if let Some(label) = &edge.label {
                    let midpoint = cubic_midpoint(start, control_a, control_b, end);
                    frame.fill_text(canvas::Text {
                        content: label.clone(),
                        position: Point::new(midpoint.x, midpoint.y + 3.0),
                        color: EDGE_LABEL_COLOR,
                        size: 9.0.into(),
                        font: CODE_FONT,
                        align_x: alignment::Horizontal::Center.into(),
                        align_y: alignment::Vertical::Top,
                        ..canvas::Text::default()
                    });
                }
            }

            for node in &self.flow.nodes {
                let Some(top_left) = positions.get(node.id) else {
                    continue;
                };
                let rect = canvas::Path::rounded_rectangle(
                    *top_left,
                    Size::new(NODE_WIDTH, NODE_HEIGHT),
                    6.0.into(),
                );
                frame.fill(&rect, NODE_FILL);
                frame.stroke(
                    &rect,
                    canvas::Stroke::default()
                        .with_color(node_border(node.kind))
                        .with_width(1.4),
                );
                let center = center(node.id);
                frame.fill_text(canvas::Text {
                    content: node.label.clone(),
                    position: Point::new(center.x, center.y),
                    max_width: NODE_WIDTH - 14.0,
                    color: theme::TEXT,
                    size: 10.5.into(),
                    font: CODE_FONT,
                    align_x: alignment::Horizontal::Center.into(),
                    align_y: alignment::Vertical::Center,
                    ..canvas::Text::default()
                });
            }
        })]
    }
}

fn node_border(kind: FlowNodeKind) -> Color {
    match kind {
        FlowNodeKind::Entry => theme::ACCENT,
        FlowNodeKind::Exit => theme::ACCENT_SECONDARY,
        FlowNodeKind::Branch | FlowNodeKind::Switch => Color::from_rgb8(216, 180, 100),
        FlowNodeKind::Loop => Color::from_rgb8(104, 160, 214),
        FlowNodeKind::Try => Color::from_rgb8(150, 128, 200),
        FlowNodeKind::Return | FlowNodeKind::Throw => DANGER,
        FlowNodeKind::Statement => NODE_BORDER,
    }
}

fn draw_arrowhead(frame: &mut canvas::Frame, from: Point, tip: Point, color: Color) {
    let direction = tip - from;
    let length = (direction.x * direction.x + direction.y * direction.y).sqrt();
    if length < 0.001 {
        return;
    }
    let unit = Vector::new(direction.x / length, direction.y / length);
    let back = Point::new(tip.x - unit.x * 7.0, tip.y - unit.y * 7.0);
    let normal = Vector::new(-unit.y, unit.x);
    for side in [-1.0, 1.0] {
        let wing = Point::new(
            back.x + normal.x * 3.4 * side,
            back.y + normal.y * 3.4 * side,
        );
        frame.stroke(
            &canvas::Path::line(tip, wing),
            canvas::Stroke::default().with_color(color).with_width(1.3),
        );
    }
}

/// Endpoints and control points of the curve that carries a loop back edge
/// from the bottom of its source box to the bottom of its target box, below
/// every node. Each back edge in the same graph gets its own `lane` so the
/// curves stay apart.
fn back_edge_curve(source: Point, target: Point, lane: usize) -> (Point, Point, Point, Point) {
    let base_y = source.y.max(target.y) + NODE_HEIGHT;
    let depth = base_y + BACK_EDGE_DROP + lane as f32 * BACK_EDGE_LANE;
    let (start, end) = if source == target {
        (
            Point::new(source.x + NODE_WIDTH * 0.75, base_y),
            Point::new(source.x + NODE_WIDTH * 0.25, base_y),
        )
    } else {
        (
            Point::new(source.x + NODE_WIDTH * 0.5, base_y),
            Point::new(target.x + NODE_WIDTH * 0.5, target.y + NODE_HEIGHT),
        )
    };
    let control_a = Point::new(start.x, depth);
    let control_b = Point::new(end.x, depth);
    (start, control_a, control_b, end)
}

/// Point on a cubic Bézier at its halfway parameter, where the loop curve
/// dips deepest.
fn cubic_midpoint(start: Point, control_a: Point, control_b: Point, end: Point) -> Point {
    Point::new(
        (start.x + 3.0 * control_a.x + 3.0 * control_b.x + end.x) / 8.0,
        (start.y + 3.0 * control_a.y + 3.0 * control_b.y + end.y) / 8.0,
    )
}

/// Id of the shared exit node, which is created right after the entry and
/// therefore has a lower id than every node that jumps to it.
fn exit_node(flow: &MethodFlow) -> Option<usize> {
    flow.nodes
        .iter()
        .find(|node| node.kind == FlowNodeKind::Exit)
        .map(|node| node.id)
}

/// An edge drawn left to right: either it targets the shared exit node or it
/// moves to a node created later. Edges returning to an earlier node are loop
/// back edges, which have no place in the layered layout.
fn is_forward_edge(flow: &MethodFlow, edge: &FlowEdge) -> bool {
    edge.to > edge.from || Some(edge.to) == exit_node(flow)
}

#[cfg(test)]
mod tests {
    use super::ChartLayout;
    use crate::packages::{FlowEdge, FlowNode, FlowNodeKind, MethodFlow};
    use iced::Point;

    fn node(id: usize, kind: FlowNodeKind) -> FlowNode {
        FlowNode {
            id,
            label: format!("n{id}"),
            kind,
            line: id + 1,
        }
    }

    fn edge(from: usize, to: usize, label: Option<&str>) -> FlowEdge {
        FlowEdge {
            from,
            to,
            label: label.map(str::to_string),
        }
    }

    #[test]
    fn layout_places_branches_beside_each_other_and_joins_afterwards() {
        // 0 entry -> 2 branch -> (true) 3, (false) 4, both -> 5 exit
        let flow = MethodFlow {
            name: "m".to_string(),
            line: 1,
            nodes: vec![
                node(0, FlowNodeKind::Entry),
                node(1, FlowNodeKind::Exit),
                node(2, FlowNodeKind::Branch),
                node(3, FlowNodeKind::Return),
                node(4, FlowNodeKind::Return),
                node(5, FlowNodeKind::Statement),
            ],
            edges: vec![
                edge(0, 2, None),
                edge(2, 3, Some("true")),
                edge(2, 4, Some("false")),
                edge(3, 5, None),
                edge(4, 5, None),
                edge(5, 1, None),
            ],
        };
        let layout = ChartLayout::compute(&flow);
        assert!(layout.positions[2].x > layout.positions[0].x);
        assert_eq!(layout.positions[3].x, layout.positions[4].x);
        assert_ne!(layout.positions[3].y, layout.positions[4].y);
        assert!(layout.positions[5].x > layout.positions[3].x);
        assert!(layout.width > 0.0 && layout.height > 0.0);
    }

    #[test]
    fn layout_ignores_back_edges_when_assigning_layers() {
        // 0 entry -> 2 loop header -> 3 body; back edge 3 -> 2; 2 -> 4 exit
        let flow = MethodFlow {
            name: "m".to_string(),
            line: 1,
            nodes: vec![
                node(0, FlowNodeKind::Entry),
                node(1, FlowNodeKind::Exit),
                node(2, FlowNodeKind::Loop),
                node(3, FlowNodeKind::Statement),
                node(4, FlowNodeKind::Statement),
            ],
            edges: vec![
                edge(0, 2, None),
                edge(2, 3, Some("true")),
                edge(3, 2, None),
                edge(2, 4, Some("false")),
                edge(4, 1, None),
            ],
        };
        let layout = ChartLayout::compute(&flow);
        // The header sits one column right of the entry, the back edge does
        // not move it further, and both loop outcomes share the next column.
        assert_eq!(
            layout.positions[2].x,
            layout.positions[0].x + super::NODE_WIDTH + super::COLUMN_GAP
        );
        assert_eq!(
            layout.positions[3].x,
            layout.positions[2].x + super::NODE_WIDTH + super::COLUMN_GAP
        );
        assert_eq!(layout.positions[3].x, layout.positions[4].x);
        assert_eq!(
            layout.positions[4].y,
            layout.positions[3].y + super::NODE_HEIGHT + super::ROW_GAP
        );
        assert!(layout.positions[1].x > layout.positions[3].x);
    }

    #[test]
    fn back_edge_curve_runs_below_the_boxes_and_ends_at_the_target_bottom() {
        let source = Point::new(320.0, 20.0);
        let target = Point::new(40.0, 20.0);
        let (start, control_a, control_b, end) = super::back_edge_curve(source, target, 0);
        let box_bottom = 20.0 + super::NODE_HEIGHT;
        assert_eq!(start.y, box_bottom);
        assert_eq!(end.y, box_bottom);
        assert_eq!(end.x, target.x + super::NODE_WIDTH / 2.0);
        assert!(control_a.y > box_bottom && control_b.y > box_bottom);
        assert_eq!(control_a.y, control_b.y);
        // The control points pull the middle of the curve below the boxes.
        let midpoint = super::cubic_midpoint(start, control_a, control_b, end);
        assert!(midpoint.y > box_bottom);

        let (_, deeper_a, _, deeper_end) = super::back_edge_curve(source, target, 2);
        assert!(deeper_a.y > control_a.y);
        assert_eq!(deeper_end, end);
    }

    #[test]
    fn self_loop_leaves_and_enters_the_same_box_at_different_points() {
        let node = Point::new(100.0, 20.0);
        let (start, _, _, end) = super::back_edge_curve(node, node, 0);
        assert_ne!(start.x, end.x);
        assert_eq!(start.y, 20.0 + super::NODE_HEIGHT);
        assert_eq!(end.y, 20.0 + super::NODE_HEIGHT);
    }

    #[test]
    fn layout_reserves_room_below_the_nodes_for_back_edges() {
        let straight = MethodFlow {
            name: "m".to_string(),
            line: 1,
            nodes: vec![
                node(0, FlowNodeKind::Entry),
                node(1, FlowNodeKind::Exit),
                node(2, FlowNodeKind::Statement),
            ],
            edges: vec![edge(0, 2, None), edge(2, 1, None)],
        };
        let looped = MethodFlow {
            name: "m".to_string(),
            line: 1,
            nodes: vec![
                node(0, FlowNodeKind::Entry),
                node(1, FlowNodeKind::Exit),
                node(2, FlowNodeKind::Loop),
                node(3, FlowNodeKind::Statement),
            ],
            edges: vec![
                edge(0, 2, None),
                edge(2, 3, Some("true")),
                edge(3, 2, None),
                edge(2, 1, Some("false")),
            ],
        };
        let straight_layout = ChartLayout::compute(&straight);
        let looped_layout = ChartLayout::compute(&looped);
        let expected_node_height =
            super::MARGIN * 2.0 + super::NODE_HEIGHT + super::MARGIN + super::BACK_EDGE_DROP + 16.0;
        assert!(
            looped_layout.height >= expected_node_height,
            "looped height {} leaves room for the back edge",
            looped_layout.height
        );
        // The straight graph has a diagonal edge 0 -> 1 that is forward, so
        // it reserves no extra bottom space.
        assert!(straight_layout.height < looped_layout.height);
    }
}
