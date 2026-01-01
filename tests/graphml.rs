use petgraph::graph::Graph;
use petgraph_graphml::{GraphMl, GraphMlParser, OnUnknownAttribute};

#[test]
fn single_node() {
    let mut deps = Graph::<&str, &str>::new();
    deps.add_node("petgraph");

    let graphml = GraphMl::new(&deps).pretty_print(true);
    let xml = graphml.to_string();
    let expected = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <graph edgedefault="directed">
    <node id="n0" />
  </graph>
</graphml>"#;

    assert_eq!(expected, xml);
}

#[test]
fn single_node_disable_pretty() {
    let mut deps = Graph::<&str, &str>::new();
    deps.add_node("petgraph");

    let graphml = GraphMl::new(&deps).pretty_print(false);
    let xml = graphml.to_string();
    let expected = r#"<?xml version="1.0" encoding="UTF-8"?><graphml xmlns="http://graphml.graphdrawing.org/xmlns"><graph edgedefault="directed"><node id="n0" /></graph></graphml>"#;

    assert_eq!(expected, xml);
}

#[test]
fn single_node_with_display_weight() {
    let mut deps = Graph::<&str, &str>::new();
    deps.add_node("petgraph");

    let graphml = GraphMl::new(&deps)
        .pretty_print(true)
        .export_node_weights_display();
    let xml = graphml.to_string();
    let expected = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <key id="weight" for="node" attr.name="weight" attr.type="string" />
  <graph edgedefault="directed">
    <node id="n0">
      <data key="weight">petgraph</data>
    </node>
  </graph>
</graphml>"#;

    assert_eq!(expected, xml);
}

#[test]
fn single_edge() {
    let mut deps = Graph::<&str, &str>::new();
    let pg = deps.add_node("petgraph");
    let fb = deps.add_node("fixedbitset");
    deps.extend_with_edges(&[(pg, fb)]);

    let graphml = GraphMl::new(&deps).pretty_print(true);
    let xml = graphml.to_string();
    let expected = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <graph edgedefault="directed">
    <node id="n0" />
    <node id="n1" />
    <edge id="e0" source="n0" target="n1" />
  </graph>
</graphml>"#;
    assert_eq!(expected, xml);
}

#[test]
fn single_edge_with_display_weight() {
    let mut deps = Graph::<&str, &str>::new();
    let pg = deps.add_node("petgraph");
    let fb = deps.add_node("fixedbitset");
    deps.update_edge(pg, fb, "depends on");

    let graphml = GraphMl::new(&deps)
        .pretty_print(true)
        .export_edge_weights_display();
    let xml = graphml.to_string();
    let expected = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <key id="weight" for="edge" attr.name="weight" attr.type="string" />
  <graph edgedefault="directed">
    <node id="n0" />
    <node id="n1" />
    <edge id="e0" source="n0" target="n1">
      <data key="weight">depends on</data>
    </edge>
  </graph>
</graphml>"#;
    assert_eq!(expected, xml);
}

#[test]
fn node_and_edge_display_weight() {
    let mut deps = Graph::<&str, &str>::new();
    let pg = deps.add_node("petgraph");
    let fb = deps.add_node("fixedbitset");
    deps.update_edge(pg, fb, "depends on");

    let graphml = GraphMl::new(&deps)
        .pretty_print(true)
        .export_edge_weights_display()
        .export_node_weights_display();
    let xml = graphml.to_string();
    let expected1 = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
"#;

    let expected2 = r#"<key id="weight" for="node" attr.name="weight" attr.type="string" />"#;
    let expected3 = r#"<key id="weight" for="edge" attr.name="weight" attr.type="string" />"#;
    let expected4 = r#"</graphml>"#;

    // HashSet output is unordered, therefore we do not know the order of the keys
    assert!(xml.starts_with(expected1));
    assert!(xml.contains(expected2));
    assert!(xml.contains(expected3));
    assert!(xml.ends_with(expected4));
}

// ============================================================================
// Parser Tests
// ============================================================================

#[test]
fn parse_simple_directed_graph() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <graph edgedefault="directed">
    <node id="n0" />
    <node id="n1" />
    <edge source="n0" target="n1" />
  </graph>
</graphml>"#;

    let graph = GraphMlParser::<String, String>::new()
        .parse_str(xml)
        .unwrap();

    assert!(graph.is_directed());
    assert_eq!(graph.node_count(), 2);
    assert_eq!(graph.edge_count(), 1);
}

#[test]
fn parse_simple_undirected_graph() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <graph edgedefault="undirected">
    <node id="n0" />
    <node id="n1" />
    <edge source="n0" target="n1" />
  </graph>
</graphml>"#;

    let graph = GraphMlParser::<String, String>::new()
        .parse_str(xml)
        .unwrap();

    assert!(!graph.is_directed());
    assert_eq!(graph.node_count(), 2);
    assert_eq!(graph.edge_count(), 1);
}

#[test]
fn parse_graph_with_node_weights() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <key id="weight" for="node" attr.name="weight" attr.type="string" />
  <graph edgedefault="directed">
    <node id="n0"><data key="weight">Node A</data></node>
    <node id="n1"><data key="weight">Node B</data></node>
    <edge source="n0" target="n1" />
  </graph>
</graphml>"#;

    let graph = GraphMlParser::<String, String>::new()
        .node_weight_parser(Box::new(|attrs| {
            attrs.get("weight").cloned().unwrap_or_default()
        }))
        .parse_str(xml)
        .unwrap();

    let directed = graph.into_directed().unwrap();
    assert_eq!(directed.node_count(), 2);

    // Check node weights
    let weights: Vec<_> = directed.node_weights().collect();
    assert_eq!(weights[0], "Node A");
    assert_eq!(weights[1], "Node B");
}

#[test]
fn parse_graph_with_edge_weights() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <key id="weight" for="edge" attr.name="weight" attr.type="string" />
  <graph edgedefault="directed">
    <node id="n0" />
    <node id="n1" />
    <edge source="n0" target="n1"><data key="weight">depends on</data></edge>
  </graph>
</graphml>"#;

    let graph = GraphMlParser::<String, String>::new()
        .edge_weight_parser(Box::new(|attrs| {
            attrs.get("weight").cloned().unwrap_or_default()
        }))
        .parse_str(xml)
        .unwrap();

    let directed = graph.into_directed().unwrap();
    assert_eq!(directed.edge_count(), 1);

    // Check edge weight
    let weights: Vec<_> = directed.edge_weights().collect();
    assert_eq!(weights[0], "depends on");
}

#[test]
fn parse_roundtrip_directed() {
    // Create original graph
    let mut original = Graph::<&str, &str>::new();
    let n0 = original.add_node("petgraph");
    let n1 = original.add_node("fixedbitset");
    original.update_edge(n0, n1, "depends on");

    // Export to GraphML
    let graphml = GraphMl::new(&original)
        .export_node_weights_display()
        .export_edge_weights_display();
    let xml = graphml.to_string();

    // Parse back
    let parsed = GraphMlParser::<String, String>::new()
        .node_weight_parser(Box::new(|attrs| {
            attrs.get("weight").cloned().unwrap_or_default()
        }))
        .edge_weight_parser(Box::new(|attrs| {
            attrs.get("weight").cloned().unwrap_or_default()
        }))
        .parse_str(&xml)
        .unwrap();

    // Verify structure
    assert!(parsed.is_directed());
    assert_eq!(parsed.node_count(), 2);
    assert_eq!(parsed.edge_count(), 1);

    let directed = parsed.into_directed().unwrap();
    let node_weights: Vec<_> = directed.node_weights().collect();
    assert_eq!(node_weights[0], "petgraph");
    assert_eq!(node_weights[1], "fixedbitset");

    let edge_weights: Vec<_> = directed.edge_weights().collect();
    assert_eq!(edge_weights[0], "depends on");
}

#[test]
fn parse_missing_node_error() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <graph edgedefault="directed">
    <node id="n0" />
    <edge source="n0" target="n99" />
  </graph>
</graphml>"#;

    let result = GraphMlParser::<String, String>::new().parse_str(xml);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(matches!(err, petgraph_graphml::GraphMlError::MissingNode(_)));
}

#[test]
fn parse_strict_mode_unknown_attribute() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <graph edgedefault="directed">
    <node id="n0"><data key="unknown">value</data></node>
  </graph>
</graphml>"#;

    // Default: ignore unknown attributes
    let result = GraphMlParser::<String, String>::new().parse_str(xml);
    assert!(result.is_ok());

    // Strict mode: error on unknown attributes
    let result = GraphMlParser::<String, String>::new()
        .on_unknown_attribute(OnUnknownAttribute::Error)
        .parse_str(xml);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(matches!(
        err,
        petgraph_graphml::GraphMlError::UnknownAttribute { .. }
    ));
}

#[test]
fn parse_into_directed_and_undirected() {
    let directed_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <graph edgedefault="directed">
    <node id="n0" />
  </graph>
</graphml>"#;

    let undirected_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <graph edgedefault="undirected">
    <node id="n0" />
  </graph>
</graphml>"#;

    let directed = GraphMlParser::<String, String>::new()
        .parse_str(directed_xml)
        .unwrap();
    assert!(directed.into_directed().is_some());

    let directed2 = GraphMlParser::<String, String>::new()
        .parse_str(directed_xml)
        .unwrap();
    assert!(directed2.into_undirected().is_none());

    let undirected = GraphMlParser::<String, String>::new()
        .parse_str(undirected_xml)
        .unwrap();
    assert!(undirected.into_undirected().is_some());

    let undirected2 = GraphMlParser::<String, String>::new()
        .parse_str(undirected_xml)
        .unwrap();
    assert!(undirected2.into_directed().is_none());
}

#[test]
fn parse_with_custom_parsers() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <key id="name" for="node" attr.name="name" attr.type="string" />
  <key id="cost" for="edge" attr.name="cost" attr.type="string" />
  <graph edgedefault="directed">
    <node id="n0"><data key="name">Start</data></node>
    <node id="n1"><data key="name">End</data></node>
    <edge source="n0" target="n1"><data key="cost">42</data></edge>
  </graph>
</graphml>"#;

    let graph = GraphMlParser::with_parsers(
        Box::new(|attrs| attrs.get("name").cloned().unwrap_or_else(|| "unnamed".to_string())),
        Box::new(|attrs| {
            attrs
                .get("cost")
                .and_then(|s| s.parse::<i32>().ok())
                .unwrap_or(0)
        }),
    )
    .parse_str(xml)
    .unwrap();

    let directed: petgraph::graph::DiGraph<String, i32> = graph.into_directed().unwrap();

    let node_weights: Vec<_> = directed.node_weights().collect();
    assert_eq!(node_weights[0], "Start");
    assert_eq!(node_weights[1], "End");

    let edge_weights: Vec<_> = directed.edge_weights().collect();
    assert_eq!(edge_weights[0], &42);
}

#[test]
fn parse_multiple_edges() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<graphml xmlns="http://graphml.graphdrawing.org/xmlns">
  <graph edgedefault="directed">
    <node id="n0" />
    <node id="n1" />
    <node id="n2" />
    <edge source="n0" target="n1" />
    <edge source="n1" target="n2" />
    <edge source="n0" target="n2" />
  </graph>
</graphml>"#;

    let graph = GraphMlParser::<(), ()>::new().parse_str(xml).unwrap();

    assert_eq!(graph.node_count(), 3);
    assert_eq!(graph.edge_count(), 3);
}
