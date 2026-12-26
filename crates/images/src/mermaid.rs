//! A Mermaid diagram as a picture: its source read and laid out by `mermaid-rs-renderer`, drawn in the colours and
//! the face it is given, as an SVG that stays sharp at any size. One that cannot be read says which line is at fault
//! and why, in words. Draws no window: `crate::diagrams` keeps what is made here and shows it.

use artoo_core::markdown::Mark;
use mermaid_rs_renderer::ir::{EdgeStyleOverride, NodeStyle};
use mermaid_rs_renderer::{
    DiagramKind, Graph, LayoutConfig, NodeShape, ParseError, Theme, compute_layout, parse_mermaid,
    parse_mermaid_strict, render_svg,
};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The longest source drawn: past it the layout may take longer than anyone waits for it.
const MOST: usize = 64 * 1024;

/// The colours a diagram is drawn in, each as SVG writes it, none see-through; and its face.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Look {
    pub face: String,
    pub back: String,
    pub text: String,
    pub node: String,
    pub edge_of_node: String,
    /// A question's diamond.
    pub ask: String,
    pub edge_of_ask: String,
    pub line: String,
    /// A group's ground.
    pub group: String,
    pub note: String,
    pub edge_of_note: String,
    pub added: String,
    pub added_ground: String,
    pub removed: String,
    pub removed_ground: String,
    /// A pie's parts, a history's branches.
    pub hues: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Made {
    Svg {
        svg: String,
        size: (f32, f32),
    },
    /// Not drawn: the line at fault (0-based), when it is known, and why.
    Not {
        line: Option<usize>,
        why: String,
    },
}

/// `source` drawn; with `against`, the version beside it, what is only in this one marked as the `Mark` says.
pub(crate) fn draw(source: &str, against: Option<(&str, Mark)>, look: &Look) -> Made {
    if source.len() > MOST {
        return not(None, "it is too long to draw");
    }
    // The library is young: a source it trips on is one not drawn, never the app gone.
    catch_unwind(AssertUnwindSafe(|| drawn(source, against, look)))
        .unwrap_or_else(|_| not(None, "it could not be laid out"))
}

fn not(line: Option<usize>, why: impl Into<String>) -> Made {
    Made::Not {
        line,
        why: why.into(),
    }
}

fn drawn(source: &str, against: Option<(&str, Mark)>, look: &Look) -> Made {
    let mut graph = match parse_mermaid_strict(source) {
        Ok(parsed) => parsed.graph,
        Err(e) => return fault(source, &e),
    };
    if by_nodes(graph.kind) && graph.nodes.is_empty() {
        return not(None, "there is nothing in it to draw");
    }
    for (id, node) in &graph.nodes {
        if node.shape == NodeShape::Diamond && !styled(&graph, id) {
            let style = NodeStyle {
                fill: Some(look.ask.clone()),
                stroke: Some(look.edge_of_ask.clone()),
                ..Default::default()
            };
            graph.node_styles.insert(id.clone(), style);
        }
    }
    if let Some((other, mark)) = against
        && let Ok(other) = parse_mermaid(other)
        && other.graph.kind == graph.kind
    {
        mark_new(&mut graph, &other.graph, mark, look);
    }
    // Thinner than the library's 2, as the app's own lines are.
    graph
        .edge_style_default
        .get_or_insert_default()
        .stroke_width = Some(1.5);
    let (theme, config) = (theme(look), config(look));
    let layout = compute_layout(&graph, &theme, &config);
    let svg = render_svg(&layout, &theme, &config);
    // A label is escaped, a colour the source sets is not: nothing it writes may bring a file into the picture.
    if ["<image", "<use", "<style", "<feImage"]
        .iter()
        .any(|t| svg.contains(t))
    {
        return not(None, "it asks for more than a drawing");
    }
    match size(&svg) {
        Some(size) => Made::Svg { svg, size },
        None => not(None, "there is nothing in it to draw"),
    }
}

/// Whether a diagram of this kind is nodes and the lines between them.
fn by_nodes(kind: DiagramKind) -> bool {
    use DiagramKind::*;
    matches!(kind, Flowchart | Class | State | Er | Requirement)
}

/// Whether the source gives the node colours of its own.
fn styled(graph: &Graph, id: &str) -> bool {
    graph.node_styles.contains_key(id) || graph.node_classes.contains_key(id)
}

/// What `graph` has and `other` does not, in the mark's colour; what went dashed too.
fn mark_new(graph: &mut Graph, other: &Graph, mark: Mark, look: &Look) {
    let (ink, ground, dash) = match mark {
        Mark::Added => (&look.added, &look.added_ground, None),
        Mark::Removed => (&look.removed, &look.removed_ground, Some("4 3".to_owned())),
    };
    let new: Vec<String> = (graph.nodes.iter())
        .filter(|(id, n)| other.nodes.get(*id).is_none_or(|o| o.label != n.label))
        .map(|(id, _)| id.clone())
        .collect();
    for id in new {
        let style = graph.node_styles.entry(id).or_default();
        style.fill = Some(ground.clone());
        style.stroke = Some(ink.clone());
        style.stroke_dasharray = dash.clone();
    }
    // Lines alike are counted: a second one between the same two is new.
    type Ends<'a> = (&'a str, &'a str, Option<&'a str>);
    let mut had: HashMap<Ends, usize> = HashMap::new();
    for e in &other.edges {
        *had.entry((&e.from, &e.to, e.label.as_deref())).or_default() += 1;
    }
    let mut lines = Vec::new();
    for (n, e) in graph.edges.iter().enumerate() {
        match had.get_mut(&(e.from.as_str(), e.to.as_str(), e.label.as_deref())) {
            Some(left) if *left > 0 => *left -= 1,
            _ => lines.push(n),
        }
    }
    for n in lines {
        graph.edge_styles.insert(
            n,
            EdgeStyleOverride {
                stroke: Some(ink.clone()),
                dasharray: dash.clone(),
                ..Default::default()
            },
        );
    }
}

/// Why `source` was not read, and where.
fn fault(source: &str, e: &ParseError) -> Made {
    let at = |line: &u32| (*line as usize).saturating_sub(1);
    match e {
        ParseError::UnknownParticipant { name, line, .. } => not(
            Some(at(line)),
            format!("{name} on line {line} is no participant of it"),
        ),
        ParseError::UnclosedSubgraph { opened_at } => not(
            Some(at(opened_at)),
            format!("what opens on line {opened_at} has no end"),
        ),
        ParseError::InvalidDirective { line, .. } => not(
            Some(at(line)),
            format!("the settings on line {line} are not written right"),
        ),
        ParseError::UnexpectedToken {
            line,
            found,
            expected,
            ..
        } => match expected.split_once("edge syntax: ") {
            // The parser's own words, with the line as it was read.
            Some((_, text)) => match line_of(source, text) {
                Some(n) => arrow(source, n),
                None => not(None, "one of its arrows is not written right"),
            },
            None if expected.contains("diagram header") => {
                not(Some(first(source)), "it is no kind of diagram Artoo knows")
            }
            None if found == "end" => not(
                Some(at(line)),
                format!("the end on line {line} closes nothing"),
            ),
            None if *line > 1 => arrow(source, at(line)),
            None => not(None, "it is not written as Mermaid reads it"),
        },
        _ => not(None, "it is not written as Mermaid reads it"),
    }
}

/// What is wrong with the arrow on line `n`.
fn arrow(source: &str, n: usize) -> Made {
    const ENDS: [char; 6] = ['>', '-', '=', '.', 'x', 'o'];
    let line = source.lines().nth(n).unwrap_or_default().trim();
    let open = |t: &str| t.ends_with("->") || t.ends_with("=>") || t.ends_with("--");
    let why = if open(line.trim_end_matches(';').trim_end()) {
        format!("the arrow on line {} leads nowhere", n + 1)
    } else if line.starts_with(ENDS) && line.contains("--") {
        format!("the arrow on line {} comes from nowhere", n + 1)
    } else {
        format!("the arrow on line {} is not written right", n + 1)
    };
    not(Some(n), why)
}

/// The line that says `text`, spaces aside: the parser trims what it reads.
fn line_of(source: &str, text: &str) -> Option<usize> {
    let bare = |t: &str| t.split_whitespace().collect::<String>();
    let text = bare(text);
    let lines: Vec<String> = source.lines().map(bare).collect();
    (lines.iter().position(|l| *l == text)).or_else(|| {
        (!text.is_empty())
            .then(|| lines.iter().position(|l| l.contains(&text)))
            .flatten()
    })
}

/// The first line that says anything.
fn first(source: &str) -> usize {
    (source.lines().position(|l| !l.trim().is_empty())).unwrap_or(0)
}

/// The size the picture is drawn at: its view box's, a pie's width being a share of the page's.
fn size(svg: &str) -> Option<(f32, f32)> {
    let mut sides = (view_box(svg)?.split(' ').skip(2)).map(|n| n.parse::<f32>().ok());
    let (w, h) = (sides.next()??, sides.next()??);
    (w.is_finite() && h.is_finite() && w >= 1. && h >= 1.).then_some((w, h))
}

/// `svg` drawn `w` × `h`, on `ground` when it is given.
pub(crate) fn sized(svg: &str, w: f32, h: f32, ground: Option<&str>) -> String {
    let (Some(end), Some((bw, bh))) = (svg.find('>'), size(svg)) else {
        return svg.to_owned();
    };
    let ground = ground.map_or(String::new(), |fill| {
        format!("<rect width=\"{bw}\" height=\"{bh}\" fill=\"{fill}\"/>")
    });
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{w}\" \
         height=\"{h}\" viewBox=\"{}\">{ground}{}",
        view_box(svg).unwrap_or_default(),
        &svg[end + 1..]
    )
}

fn view_box(svg: &str) -> Option<&str> {
    let from = svg.find(" viewBox=\"")? + " viewBox=\"".len();
    let end = svg[from..].find('"')?;
    Some(&svg[from..from + end])
}

fn config(look: &Look) -> LayoutConfig {
    let mut config = LayoutConfig {
        // Its own tables: no search through the computer's fonts, nothing written beside them.
        fast_text_metrics: true,
        ..Default::default()
    };
    config.mindmap.section_colors = look.hues.clone();
    config.mindmap.section_line_colors = look.hues.clone();
    config.mindmap.section_label_colors = vec![look.back.clone(); look.hues.len()];
    config.mindmap.root_fill = Some(look.node.clone());
    config.mindmap.root_text = Some(look.text.clone());
    config
}

fn theme(look: &Look) -> Theme {
    let c = |s: &String| s.clone();
    let hue = |n: usize| match look.hues.len() {
        0 => c(&look.line),
        len => c(&look.hues[n % len]),
    };
    Theme {
        font_family: format!("{}, Inter, sans-serif", look.face),
        font_size: 13.,
        primary_color: c(&look.node),
        primary_text_color: c(&look.text),
        primary_border_color: c(&look.edge_of_node),
        line_color: c(&look.line),
        secondary_color: c(&look.ask),
        tertiary_color: c(&look.group),
        edge_label_background: c(&look.back),
        cluster_background: c(&look.group),
        cluster_border: c(&look.edge_of_node),
        background: "none".to_owned(),
        sequence_actor_fill: c(&look.node),
        sequence_actor_border: c(&look.edge_of_node),
        sequence_actor_line: c(&look.edge_of_node),
        sequence_note_fill: c(&look.note),
        sequence_note_border: c(&look.edge_of_note),
        sequence_activation_fill: c(&look.ask),
        sequence_activation_border: c(&look.edge_of_ask),
        text_color: c(&look.text),
        git_colors: std::array::from_fn(hue),
        git_inv_colors: std::array::from_fn(hue),
        git_branch_label_colors: std::array::from_fn(|_| c(&look.back)),
        git_commit_label_color: c(&look.text),
        git_commit_label_background: c(&look.group),
        git_tag_label_color: c(&look.text),
        git_tag_label_background: c(&look.node),
        git_tag_label_border: c(&look.edge_of_node),
        pie_colors: std::array::from_fn(hue),
        pie_title_text_size: 14.,
        pie_title_text_color: c(&look.text),
        pie_section_text_size: 12.,
        // On a part of the pie, a full colour.
        pie_section_text_color: c(&look.back),
        pie_legend_text_size: 12.,
        pie_legend_text_color: c(&look.text),
        pie_stroke_color: c(&look.back),
        pie_stroke_width: 1.,
        pie_outer_stroke_width: 0.,
        pie_outer_stroke_color: c(&look.back),
        pie_opacity: 1.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOGIN: &str = "flowchart LR\n  form[Form] --> blank{Blank?}\n  blank -- yes --> error[Error]\n  blank -- no --> call[\"signIn()\"]\n  call --> ok{Ok?}\n  ok -- yes --> in[Signed in]\n  ok -- no --> error\n  error -- Try again --> form";

    fn look() -> Look {
        Look {
            face: "Inter".to_owned(),
            text: "#eeeeee".to_owned(),
            added: "#00aa00".to_owned(),
            removed: "#aa0000".to_owned(),
            added_ground: "#001100".to_owned(),
            removed_ground: "#110000".to_owned(),
            ..Default::default()
        }
    }

    fn svg(source: &str, against: Option<(&str, Mark)>) -> String {
        match draw(source, against, &look()) {
            Made::Svg { svg, size } => {
                assert!(size.0 > 1. && size.1 > 1.);
                svg
            }
            Made::Not { why, .. } => panic!("not drawn: {why}"),
        }
    }

    fn why(source: &str) -> (Option<usize>, String) {
        match draw(source, None, &look()) {
            Made::Not { line, why } => (line, why),
            Made::Svg { .. } => panic!("drawn: {source}"),
        }
    }

    #[test]
    fn a_flowchart_is_drawn_with_its_words() {
        let svg = svg(LOGIN, None);
        for word in ["Form", "Blank?", "signIn()", "Signed in", "Try again"] {
            assert!(svg.contains(word), "{word}");
        }
    }

    #[test]
    fn the_line_at_fault_is_named() {
        let cut = LOGIN.replace("ok -- no --> error", "ok -- no -->");
        assert_eq!(
            why(&cut),
            (Some(6), "the arrow on line 7 leads nowhere".to_owned())
        );
        assert_eq!(
            why("flowchart LR\n  a --> b\n  --> c"),
            (Some(2), "the arrow on line 3 comes from nowhere".to_owned())
        );
        assert_eq!(
            why("flowchart LR\n  subgraph one\n  a --> b"),
            (Some(1), "what opens on line 2 has no end".to_owned())
        );
        assert_eq!(
            why("\nnotadiagram\n  a"),
            (Some(1), "it is no kind of diagram Artoo knows".to_owned())
        );
        assert_eq!(why("flowchart LR").0, None);
        assert_eq!(why(&"x".repeat(MOST + 1)).0, None);
    }

    #[test]
    fn every_common_kind_is_drawn() {
        for source in [
            "sequenceDiagram\n  U->>A: Sign in",
            "stateDiagram-v2\n  [*] --> Idle",
            "erDiagram\n  A ||--o{ B : has",
            "classDiagram\n  A --> B",
            "pie title Time\n  \"Review\" : 60\n  \"Build\" : 40",
            "gitGraph\n  commit\n  branch b\n  commit",
            "mindmap\n  root\n    one\n    two",
        ] {
            svg(source, None);
        }
    }

    #[test]
    fn what_a_change_brings_and_takes_is_marked() {
        let was =
            "flowchart TD\n  c[Compile] --> t[Unit tests]\n  t --> s[Sign]\n  s --> p[Publish]";
        let now = "flowchart TD\n  c[Compile] --> t[Unit tests]\n  t --> l[Lint]\n  l --> s[Sign]\n  s --> p[Publish]";
        let count = |svg: &str, ink: &str| svg.matches(&format!("stroke=\"{ink}\"")).count();
        let new = svg(now, Some((was, Mark::Added)));
        assert!(count(&new, "#00aa00") >= 3, "Lint and its two arrows");
        let old = svg(was, Some((now, Mark::Removed)));
        assert!(old.contains("#aa0000") && old.contains("4 3"));
        assert!(!old.contains("#110000"), "every step of it is still there");
        assert!(!svg(was, Some((was, Mark::Added))).contains("#00aa00"));
    }

    #[test]
    fn a_picture_is_drawn_at_the_size_asked_for() {
        let svg = svg("pie title Time\n  \"Review\" : 60\n  \"Build\" : 40", None);
        let (w, h) = size(&svg).expect("its size");
        let twice = sized(&svg, w * 2., h * 2., Some("#101010"));
        assert!(twice.contains(&format!("width=\"{}\"", w * 2.)));
        assert!(twice.contains("fill=\"#101010\""));
        assert_eq!(size(&twice), Some((w, h)));
        assert_eq!(twice.matches("<svg").count(), 1);
    }

    #[test]
    fn nothing_but_a_drawing_comes_from_a_source() {
        let bad = "flowchart LR\n  a[A] --> b[B]\n  style a fill:\"/><image href=\"/etc/hosts\"/>";
        if let Made::Svg { svg, .. } = draw(bad, None, &look()) {
            assert!(!svg.contains("<image"));
        }
        let svg = svg(
            "flowchart LR\n  a[\"<image href=x>\"] --> b\n  click a \"https://x.test\"",
            None,
        );
        assert!(!svg.contains("<image"));
    }
}
