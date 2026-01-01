//! [![docs.rs badge](https://docs.rs/petgraph-graphml/badge.svg)](https://docs.rs/petgraph-graphml/)
//! [![crates.io badge](https://img.shields.io/crates/v/petgraph-graphml.svg)](https://crates.io/crates/petgraph-graphml/)
//! [![Rust CI](https://github.com/jonasbb/petgraph-graphml/workflows/Rust%20CI/badge.svg)](https://github.com/jonasbb/petgraph-graphml)
//! [![codecov](https://codecov.io/gh/jonasbb/petgraph-graphml/branch/master/graph/badge.svg)](https://codecov.io/gh/jonasbb/petgraph-graphml)
//!
//! ---
//!
//! This crate extends [petgraph][] with [GraphML][graphmlwebsite] support.
//!
//! This crate provides:
//! - [`GraphMl`] for exporting petgraph graphs to GraphML format
//! - [`GraphMlParser`] for importing GraphML files into petgraph graphs
//!
//! # Usage
//!
//! Add this to your `Cargo.toml`:
//!
//! ```toml
//! [dependencies]
//! petgraph-graphml = "5.0.0"
//! ```
//!
//! # Example
//!
//! For a simple graph like ![Graph with three nodes and two edges](https://github.com/jonasbb/petgraph-graphml/tree/master/doc/graph.png) this is the generated GraphML output.
//!
//! ```
//! # use petgraph::Graph;
//! # use petgraph_graphml::GraphMl;
//! # fn make_graph() -> Graph<u32, ()> {
//! #     let mut graph = Graph::new();
//! #     let n0 = graph.add_node(0);
//! #     let n1 = graph.add_node(1);
//! #     let n2 = graph.add_node(2);
//! #     graph.update_edge(n0, n1, ());
//! #     graph.update_edge(n1, n2, ());
//! #     graph
//! # }
//! # fn main() {
//! let graph = make_graph();
//! // Configure output settings
//! // Enable pretty printing and exporting of node weights.
//! // Use the Display implementation of NodeWeights for exporting them.
//! let graphml = GraphMl::new(&graph)
//!     .pretty_print(true)
//!     .export_node_weights_display();
//!
//! assert_eq!(
//!     graphml.to_string(),
//!     r#"<?xml version="1.0" encoding="UTF-8"?>
//! <graphml xmlns="http://graphml.graphdrawing.org/xmlns">
//!   <key id="weight" for="node" attr.name="weight" attr.type="string" />
//!   <graph edgedefault="directed">
//!     <node id="n0">
//!       <data key="weight">0</data>
//!     </node>
//!     <node id="n1">
//!       <data key="weight">1</data>
//!     </node>
//!     <node id="n2">
//!       <data key="weight">2</data>
//!     </node>
//!     <edge id="e0" source="n0" target="n1" />
//!     <edge id="e1" source="n1" target="n2" />
//!   </graph>
//! </graphml>"#
//! );
//! # }
//! ```
//!
//! # Parsing GraphML
//!
//! To parse a GraphML file into a petgraph graph:
//!
//! ```
//! # use petgraph_graphml::{GraphMlParser, ParsedGraph};
//! let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
//! <graphml xmlns="http://graphml.graphdrawing.org/xmlns">
//!   <graph edgedefault="directed">
//!     <node id="n0" />
//!     <node id="n1" />
//!     <edge source="n0" target="n1" />
//!   </graph>
//! </graphml>"#;
//!
//! let graph = GraphMlParser::<String, String>::new()
//!     .parse_str(xml)
//!     .unwrap();
//!
//! match graph {
//!     ParsedGraph::Directed(g) => assert_eq!(g.node_count(), 2),
//!     ParsedGraph::Undirected(g) => assert_eq!(g.node_count(), 2),
//! }
//! ```
//!
//! [`GraphMl`]: https://docs.rs/petgraph-graphml/*/petgraph_graphml/struct.GraphMl.html
//! [`GraphMl::to_string`]: https://docs.rs/petgraph-graphml/*/petgraph_graphml/struct.GraphMl.html#method.to_string
//! [`GraphMl::to_writer`]: https://docs.rs/petgraph-graphml/*/petgraph_graphml/struct.GraphMl.html#method.to_writer
//! [`GraphMlParser`]: https://docs.rs/petgraph-graphml/*/petgraph_graphml/struct.GraphMlParser.html
//! [graphmlwebsite]: http://graphml.graphdrawing.org/
//! [petgraph]: https://docs.rs/petgraph/

#![deny(
    missing_debug_implementations,
    missing_copy_implementations,
    missing_docs,
    trivial_casts,
    trivial_numeric_casts,
    unused_extern_crates,
    unused_import_braces,
    unused_qualifications,
    variant_size_differences
)]
#![allow(unknown_lints, clippy::return_self_not_must_use)]
#![doc(html_root_url = "https://docs.rs/petgraph-graphml/5.0.0")]

use petgraph::graph::{DiGraph, UnGraph};
use petgraph::visit::{
    EdgeRef, GraphProp, IntoEdgeReferences, IntoNodeReferences, NodeIndexable, NodeRef,
};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt::{self, Debug, Display};
use std::io::{self, Cursor, Read, Write};
use std::marker::PhantomData;
use xml::common::XmlVersion;
use xml::reader::{EventReader, XmlEvent as XmlReadEvent};
use xml::writer::events::XmlEvent;
use xml::writer::{Error as XmlError, EventWriter, Result as WriterResult};
use xml::EmitterConfig;

static NAMESPACE_URL: &str = "http://graphml.graphdrawing.org/xmlns";

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
struct Attribute {
    name: Cow<'static, str>,
    for_: For,
}

#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
enum For {
    Node,
    Edge,
}

impl For {
    fn to_str(self) -> &'static str {
        match self {
            For::Node => "node",
            For::Edge => "edge",
        }
    }
}

type PrintWeights<W> = dyn for<'a> Fn(&'a W) -> Vec<(Cow<'static, str>, Cow<'a, str>)>;

/// GraphML output printer
///
/// See the [main crate documentation](index.html) for usage instructions and examples.
pub struct GraphMl<G>
where
    G: IntoEdgeReferences,
    G: IntoNodeReferences,
{
    graph: G,
    pretty_print: bool,
    export_edges: Option<Box<PrintWeights<G::EdgeWeight>>>,
    export_nodes: Option<Box<PrintWeights<G::NodeWeight>>>,
}

impl<G> GraphMl<G>
where
    G: GraphProp,
    G: IntoNodeReferences,
    G: IntoEdgeReferences,
    G: NodeIndexable,
{
    /// Create a new GraphML printer for the graph.
    pub fn new(graph: G) -> Self {
        Self {
            graph,
            pretty_print: true,
            export_edges: None,
            export_nodes: None,
        }
    }

    /// Enable or disable pretty printing of the XML.
    ///
    /// Pretty printing enables linebreaks and indentation.
    pub fn pretty_print(mut self, state: bool) -> Self {
        self.pretty_print = state;
        self
    }

    /// Export the edge weights to GraphML.
    ///
    /// This uses the [`Display`] implementation of the edge weight type.
    /// The attribute name defaults to "weight".
    ///
    /// Once set this option cannot be disabled anymore.
    ///
    /// [`Display`]: Display
    pub fn export_edge_weights_display(self) -> Self
    where
        G::EdgeWeight: Display,
    {
        self.export_edge_weights(Box::new(|edge| {
            vec![("weight".into(), edge.to_string().into())]
        }))
    }

    /// Export the edge weights to GraphML.
    ///
    /// This uses a custom conversion function.
    /// Each edge can be converted into an arbitrary number of attributes.
    /// Each attribute is a key-value pair, represented as tuple.
    ///
    /// Once set this option cannot be disabled anymore.
    ///
    /// # Example
    ///
    /// A custom print function for the type `(String, u32)`.
    /// It will create two attributes "str attr" and "int attr" containing the string and integer part.
    ///
    /// ```
    /// # use petgraph::Graph;
    /// # use petgraph_graphml::GraphMl;
    /// # fn make_graph() -> Graph<(), (String, u32)> {
    /// #     Graph::new()
    /// # }
    /// let graph = make_graph();
    /// let graphml = GraphMl::new(&graph).export_edge_weights(Box::new(|edge| {
    ///     let &(ref s, i) = edge;
    ///     vec![
    ///         ("str attr".into(), s[..].into()),
    ///         ("int attr".into(), i.to_string().into()),
    ///     ]
    /// }));
    /// ```
    ///
    /// Currently only string attribute types are supported.
    pub fn export_edge_weights(mut self, edge_weight: Box<PrintWeights<G::EdgeWeight>>) -> Self {
        self.export_edges = Some(edge_weight);
        self
    }

    /// Export the node weights to GraphML.
    ///
    /// This uses the [`Display`] implementation of the node weight type.
    /// The attribute name defaults to "weight".
    ///
    /// Once set this option cannot be disabled anymore.
    ///
    /// [`Display`]: Display
    pub fn export_node_weights_display(self) -> Self
    where
        G::NodeWeight: Display,
    {
        self.export_node_weights(Box::new(|node| {
            vec![("weight".into(), node.to_string().into())]
        }))
    }

    /// Export the node weights to GraphML.
    ///
    /// This uses a custom conversion function.
    /// Each node can be converted into an arbitrary number of attributes.
    /// Each attribute is a key-value pair, represented as tuple.
    ///
    /// Once set this option cannot be disabled anymore.
    ///
    /// # Example
    ///
    /// A custom print function for the type `(String, u32)`.
    /// It will create two attributes "str attr" and "int attr" containing the string and integer part.
    ///
    /// ```
    /// # use petgraph::Graph;
    /// # use petgraph_graphml::GraphMl;
    /// # fn make_graph() -> Graph<(String, u32), ()> {
    /// #     Graph::new()
    /// # }
    /// let graph = make_graph();
    /// let graphml = GraphMl::new(&graph).export_node_weights(Box::new(|node| {
    ///     let &(ref s, i) = node;
    ///     vec![
    ///         ("str attr".into(), s[..].into()),
    ///         ("int attr".into(), i.to_string().into()),
    ///     ]
    /// }));
    /// ```
    ///
    /// Currently only string attribute types are supported.
    pub fn export_node_weights(mut self, node_weight: Box<PrintWeights<G::NodeWeight>>) -> Self {
        self.export_nodes = Some(node_weight);
        self
    }

    /// Write the GraphML file to the given writer.
    pub fn to_writer<W>(&self, writer: W) -> io::Result<()>
    where
        W: Write,
    {
        let mut writer = EventWriter::new_with_config(
            writer,
            EmitterConfig::new().perform_indent(self.pretty_print),
        );
        match self.emit_graphml(&mut writer) {
            Ok(()) => Ok(()),
            Err(XmlError::Io(ioerror)) => Err(ioerror),
            _ => panic!(""),
        }
    }

    fn emit_graphml<W>(&self, writer: &mut EventWriter<W>) -> WriterResult<()>
    where
        W: Write,
    {
        // XML/GraphML boilerplate
        writer.write(XmlEvent::StartDocument {
            version: XmlVersion::Version10,
            encoding: Some("UTF-8"),
            standalone: None,
        })?;
        writer.write(XmlEvent::start_element("graphml").attr("xmlns", NAMESPACE_URL))?;

        // First pass to extract keys
        // Emit <key> tags for all the attributes
        self.emit_keys(writer)?;

        // emit graph with nodes/edges and possibly weights
        self.emit_graph(writer)?;

        writer.write(XmlEvent::end_element())?; // end graphml
        Ok(())
    }

    fn extract_attributes(&self) -> HashSet<Attribute> {
        // Store information about the attributes for nodes and edges.
        // We cannot know in advance what the attribute names will be, so we just keep track of what gets emitted.
        let mut attributes: HashSet<Attribute> = HashSet::new();

        // Harvest Node Keys
        for node in self.graph.node_references() {
            if let Some(ref node_labels) = self.export_nodes {
                for (name, _) in node_labels(node.weight()) {
                    attributes.insert(Attribute {
                        name,
                        for_: For::Node,
                    });
                }
            }
        }

        // Harvest Edge Keys
        for edge in self.graph.edge_references() {
            if let Some(ref edge_labels) = self.export_edges {
                for (name, _) in edge_labels(edge.weight()) {
                    attributes.insert(Attribute {
                        name,
                        for_: For::Edge,
                    });
                }
            }
        }

        attributes
    }

    // Emit an attribute for either node or edge
    fn emit_attribute<W>(
        &self,
        writer: &mut EventWriter<W>,
        name: Cow<'static, str>,
        data: &str,
    ) -> WriterResult<()>
    where
        W: Write,
    {
        writer.write(XmlEvent::start_element("data").attr("key", &name))?;
        writer.write(XmlEvent::characters(data))?;
        writer.write(XmlEvent::end_element()) // end data
    }

    fn emit_graph<W>(&self, writer: &mut EventWriter<W>) -> WriterResult<()>
    where
        W: Write,
    {
        // convenience function to turn a NodeId into a String
        let node2str_id = |node: G::NodeId| -> String { format!("n{}", self.graph.to_index(node)) };

        // Each graph needs a default edge type
        writer.write(XmlEvent::start_element("graph").attr(
            "edgedefault",
            if self.graph.is_directed() {
                "directed"
            } else {
                "undirected"
            },
        ))?;

        // Emit nodes
        for node in self.graph.node_references() {
            writer.write(XmlEvent::start_element("node").attr("id", &node2str_id(node.id())))?;
            // Print weights
            if let Some(ref node_labels) = self.export_nodes {
                let data = node_labels(node.weight());
                for (name, data) in data {
                    self.emit_attribute(writer, name, &data)?;
                }
            }
            writer.write(XmlEvent::end_element())?; // end node
        }

        // Emit edges
        for (i, edge) in self.graph.edge_references().enumerate() {
            writer.write(
                XmlEvent::start_element("edge")
                    .attr("id", &format!("e{i}"))
                    .attr("source", &node2str_id(edge.source()))
                    .attr("target", &node2str_id(edge.target())),
            )?;
            // Print weights
            if let Some(ref edge_labels) = self.export_edges {
                let data = edge_labels(edge.weight());
                for (name, data) in data {
                    self.emit_attribute(writer, name, &data)?;
                }
            }
            writer.write(XmlEvent::end_element())?; // end edge
        }
        writer.write(XmlEvent::end_element()) // end graph
    }

    fn emit_keys<W>(&self, writer: &mut EventWriter<W>) -> WriterResult<()>
    where
        W: Write,
    {
        for attr in self.extract_attributes() {
            writer.write(
                XmlEvent::start_element("key")
                    .attr("id", &attr.name)
                    .attr("for", attr.for_.to_str())
                    .attr("attr.name", &attr.name)
                    .attr("attr.type", "string"),
            )?;
            writer.write(XmlEvent::end_element())?; // end key
        }
        Ok(())
    }
}

impl<G> Debug for GraphMl<G>
where
    G: Debug,
    G: IntoEdgeReferences,
    G: IntoNodeReferences,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GraphMl")
            .field("graph", &self.graph)
            .field("pretty_print", &self.pretty_print)
            .field("export_edges", &self.export_edges.is_some())
            .field("export_nodes", &self.export_nodes.is_some())
            .finish()
    }
}

impl<G> Display for GraphMl<G>
where
    G: Debug,
    G: IntoEdgeReferences,
    G: IntoNodeReferences,
    G: GraphProp,
    G: NodeIndexable,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut buff = Cursor::new(Vec::new());
        self.to_writer(&mut buff)
            .expect("Writing to a Cursor should never create IO errors.");
        let s = String::from_utf8(buff.into_inner()).unwrap();
        write!(f, "{}", &s)
    }
}

// ============================================================================
// GraphML Parser
// ============================================================================

/// Error type for GraphML parsing operations.
#[derive(Debug)]
pub enum GraphMlError {
    /// XML parsing error from the underlying XML parser.
    Xml(xml::reader::Error),
    /// IO error during reading.
    Io(io::Error),
    /// Invalid GraphML structure (missing required elements, invalid format).
    InvalidStructure(String),
    /// Reference to a node that doesn't exist in the graph.
    MissingNode(String),
    /// Unknown attribute encountered in strict mode.
    UnknownAttribute {
        /// The name of the unknown attribute.
        name: String,
        /// Whether this is for a node or edge.
        element: String,
    },
}

impl Display for GraphMlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GraphMlError::Xml(e) => write!(f, "XML parsing error: {}", e),
            GraphMlError::Io(e) => write!(f, "IO error: {}", e),
            GraphMlError::InvalidStructure(msg) => write!(f, "Invalid GraphML structure: {}", msg),
            GraphMlError::MissingNode(id) => write!(f, "Missing node reference: {}", id),
            GraphMlError::UnknownAttribute { name, element } => {
                write!(f, "Unknown attribute '{}' for {}", name, element)
            }
        }
    }
}

impl Error for GraphMlError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            GraphMlError::Xml(e) => Some(e),
            GraphMlError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<xml::reader::Error> for GraphMlError {
    fn from(err: xml::reader::Error) -> Self {
        GraphMlError::Xml(err)
    }
}

impl From<io::Error> for GraphMlError {
    fn from(err: io::Error) -> Self {
        GraphMlError::Io(err)
    }
}

/// Result type for GraphML parsing operations.
pub type GraphMlResult<T> = Result<T, GraphMlError>;

/// A parsed graph that can be either directed or undirected.
///
/// The graph type is determined by the `edgedefault` attribute in the GraphML file.
#[derive(Debug, Clone)]
pub enum ParsedGraph<N, E> {
    /// A directed graph (`edgedefault="directed"`).
    Directed(DiGraph<N, E>),
    /// An undirected graph (`edgedefault="undirected"`).
    Undirected(UnGraph<N, E>),
}

impl<N, E> ParsedGraph<N, E> {
    /// Returns the number of nodes in the graph.
    pub fn node_count(&self) -> usize {
        match self {
            ParsedGraph::Directed(g) => g.node_count(),
            ParsedGraph::Undirected(g) => g.node_count(),
        }
    }

    /// Returns the number of edges in the graph.
    pub fn edge_count(&self) -> usize {
        match self {
            ParsedGraph::Directed(g) => g.edge_count(),
            ParsedGraph::Undirected(g) => g.edge_count(),
        }
    }

    /// Returns `true` if the graph is directed.
    pub fn is_directed(&self) -> bool {
        matches!(self, ParsedGraph::Directed(_))
    }

    /// Converts into a directed graph, returning `None` if undirected.
    pub fn into_directed(self) -> Option<DiGraph<N, E>> {
        match self {
            ParsedGraph::Directed(g) => Some(g),
            ParsedGraph::Undirected(_) => None,
        }
    }

    /// Converts into an undirected graph, returning `None` if directed.
    pub fn into_undirected(self) -> Option<UnGraph<N, E>> {
        match self {
            ParsedGraph::Directed(_) => None,
            ParsedGraph::Undirected(g) => Some(g),
        }
    }
}

/// Behavior when encountering unknown attributes during parsing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OnUnknownAttribute {
    /// Ignore unknown attributes (default).
    #[default]
    Ignore,
    /// Return an error when an unknown attribute is encountered.
    Error,
}

/// Type alias for node weight parser functions.
type ParseNodeWeight<N> = dyn Fn(&HashMap<String, String>) -> N;

/// Type alias for edge weight parser functions.
type ParseEdgeWeight<E> = dyn Fn(&HashMap<String, String>) -> E;

/// GraphML parser for importing GraphML files into petgraph graphs.
///
/// This parser supports reading GraphML files and converting them into
/// petgraph `DiGraph` or `UnGraph` based on the `edgedefault` attribute.
///
/// # Example
///
/// ```
/// use petgraph_graphml::{GraphMlParser, ParsedGraph};
///
/// let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
/// <graphml xmlns="http://graphml.graphdrawing.org/xmlns">
///   <key id="weight" for="node" attr.name="weight" attr.type="string" />
///   <graph edgedefault="directed">
///     <node id="n0"><data key="weight">Node 0</data></node>
///     <node id="n1"><data key="weight">Node 1</data></node>
///     <edge source="n0" target="n1" />
///   </graph>
/// </graphml>"#;
///
/// let graph = GraphMlParser::<String, String>::new()
///     .parse_str(xml)
///     .unwrap();
///
/// assert!(graph.is_directed());
/// assert_eq!(graph.node_count(), 2);
/// assert_eq!(graph.edge_count(), 1);
/// ```
pub struct GraphMlParser<N, E> {
    on_unknown_attribute: OnUnknownAttribute,
    node_parser: Option<Box<ParseNodeWeight<N>>>,
    edge_parser: Option<Box<ParseEdgeWeight<E>>>,
    _marker: PhantomData<(N, E)>,
}

impl<N, E> Debug for GraphMlParser<N, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GraphMlParser")
            .field("on_unknown_attribute", &self.on_unknown_attribute)
            .field("node_parser", &self.node_parser.is_some())
            .field("edge_parser", &self.edge_parser.is_some())
            .finish()
    }
}

impl<N, E> Default for GraphMlParser<N, E>
where
    N: Default,
    E: Default,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<N, E> GraphMlParser<N, E>
where
    N: Default,
    E: Default,
{
    /// Create a new GraphML parser with default settings.
    ///
    /// By default, unknown attributes are ignored and weights default to
    /// `Default::default()` if no parser is specified.
    pub fn new() -> Self {
        Self {
            on_unknown_attribute: OnUnknownAttribute::Ignore,
            node_parser: None,
            edge_parser: None,
            _marker: PhantomData,
        }
    }
}

impl<N, E> GraphMlParser<N, E> {
    /// Create a new GraphML parser with custom weight parsers.
    ///
    /// Use this when your weight types don't implement `Default`.
    pub fn with_parsers(
        node_parser: Box<ParseNodeWeight<N>>,
        edge_parser: Box<ParseEdgeWeight<E>>,
    ) -> Self {
        Self {
            on_unknown_attribute: OnUnknownAttribute::Ignore,
            node_parser: Some(node_parser),
            edge_parser: Some(edge_parser),
            _marker: PhantomData,
        }
    }

    /// Set the behavior when encountering unknown attributes.
    ///
    /// By default, unknown attributes are ignored.
    pub fn on_unknown_attribute(mut self, behavior: OnUnknownAttribute) -> Self {
        self.on_unknown_attribute = behavior;
        self
    }

    /// Set a custom parser for node weights.
    ///
    /// The parser receives a map of attribute names to values for each node.
    pub fn node_weight_parser(mut self, parser: Box<ParseNodeWeight<N>>) -> Self {
        self.node_parser = Some(parser);
        self
    }

    /// Set a custom parser for edge weights.
    ///
    /// The parser receives a map of attribute names to values for each edge.
    pub fn edge_weight_parser(mut self, parser: Box<ParseEdgeWeight<E>>) -> Self {
        self.edge_parser = Some(parser);
        self
    }

    /// Parse a GraphML string into a graph.
    pub fn parse_str(&self, s: &str) -> GraphMlResult<ParsedGraph<N, E>>
    where
        N: Default,
        E: Default,
    {
        self.parse_reader(s.as_bytes())
    }

    /// Parse GraphML from a reader into a graph.
    pub fn parse_reader<R: Read>(&self, reader: R) -> GraphMlResult<ParsedGraph<N, E>>
    where
        N: Default,
        E: Default,
    {
        let parser = EventReader::new(reader);
        self.parse_events(parser)
    }

    fn parse_events<R: Read>(&self, parser: EventReader<R>) -> GraphMlResult<ParsedGraph<N, E>>
    where
        N: Default,
        E: Default,
    {
        let mut keys: HashMap<String, KeyDef> = HashMap::new();
        let mut node_ids: HashMap<String, usize> = HashMap::new();
        let mut nodes: Vec<(String, HashMap<String, String>)> = Vec::new();
        let mut edges: Vec<(String, String, HashMap<String, String>)> = Vec::new();
        let mut is_directed = true; // default

        #[derive(Debug, Clone)]
        enum State {
            Start,
            InGraphMl,
            InGraph,
            InNode(String, HashMap<String, String>),
            InEdge(String, String, HashMap<String, String>),
            InData(Box<State>, String, String),
        }

        let mut state = State::Start;

        for event in parser {
            let event = event?;
            match event {
                XmlReadEvent::StartElement {
                    name, attributes, ..
                } => {
                    state = match (state, name.local_name.as_str()) {
                        (State::Start, "graphml") => State::InGraphMl,
                        (State::InGraphMl, "key") => {
                            let mut id = String::new();
                            let mut for_ = String::new();
                            let mut attr_name = String::new();
                            let mut attr_type = String::new();

                            for attr in &attributes {
                                match attr.name.local_name.as_str() {
                                    "id" => id = attr.value.clone(),
                                    "for" => for_ = attr.value.clone(),
                                    "attr.name" => attr_name = attr.value.clone(),
                                    "attr.type" => attr_type = attr.value.clone(),
                                    _ => {}
                                }
                            }

                            if !id.is_empty() {
                                keys.insert(
                                    id.clone(),
                                    KeyDef {
                                        id,
                                        for_,
                                        attr_name,
                                        attr_type,
                                    },
                                );
                            }
                            State::InGraphMl
                        }
                        (State::InGraphMl, "graph") => {
                            for attr in &attributes {
                                if attr.name.local_name == "edgedefault" {
                                    is_directed = attr.value != "undirected";
                                }
                            }
                            State::InGraph
                        }
                        (State::InGraph, "node") => {
                            let mut node_id = String::new();
                            for attr in &attributes {
                                if attr.name.local_name == "id" {
                                    node_id = attr.value.clone();
                                }
                            }
                            if node_id.is_empty() {
                                return Err(GraphMlError::InvalidStructure(
                                    "Node without id attribute".to_string(),
                                ));
                            }
                            State::InNode(node_id, HashMap::new())
                        }
                        (State::InGraph, "edge") => {
                            let mut source = String::new();
                            let mut target = String::new();
                            for attr in &attributes {
                                match attr.name.local_name.as_str() {
                                    "source" => source = attr.value.clone(),
                                    "target" => target = attr.value.clone(),
                                    _ => {}
                                }
                            }
                            if source.is_empty() || target.is_empty() {
                                return Err(GraphMlError::InvalidStructure(
                                    "Edge without source or target".to_string(),
                                ));
                            }
                            State::InEdge(source, target, HashMap::new())
                        }
                        (State::InNode(id, attrs), "data") => {
                            let mut key = String::new();
                            for attr in &attributes {
                                if attr.name.local_name == "key" {
                                    key = attr.value.clone();
                                }
                            }
                            State::InData(Box::new(State::InNode(id, attrs)), key, String::new())
                        }
                        (State::InEdge(src, tgt, attrs), "data") => {
                            let mut key = String::new();
                            for attr in &attributes {
                                if attr.name.local_name == "key" {
                                    key = attr.value.clone();
                                }
                            }
                            State::InData(
                                Box::new(State::InEdge(src, tgt, attrs)),
                                key,
                                String::new(),
                            )
                        }
                        (s, _) => s, // ignore unknown elements
                    };
                }
                XmlReadEvent::Characters(text) => {
                    if let State::InData(parent, key, mut value) = state {
                        value.push_str(&text);
                        state = State::InData(parent, key, value);
                    }
                }
                XmlReadEvent::EndElement { name } => {
                    state = match (state, name.local_name.as_str()) {
                        (State::InData(parent, key, value), "data") => {
                            match *parent {
                                State::InNode(id, mut attrs) => {
                                    // Check for unknown attributes in strict mode
                                    if self.on_unknown_attribute == OnUnknownAttribute::Error
                                        && !keys.contains_key(&key)
                                    {
                                        return Err(GraphMlError::UnknownAttribute {
                                            name: key,
                                            element: "node".to_string(),
                                        });
                                    }
                                    attrs.insert(key, value);
                                    State::InNode(id, attrs)
                                }
                                State::InEdge(src, tgt, mut attrs) => {
                                    if self.on_unknown_attribute == OnUnknownAttribute::Error
                                        && !keys.contains_key(&key)
                                    {
                                        return Err(GraphMlError::UnknownAttribute {
                                            name: key,
                                            element: "edge".to_string(),
                                        });
                                    }
                                    attrs.insert(key, value);
                                    State::InEdge(src, tgt, attrs)
                                }
                                _ => *parent,
                            }
                        }
                        (State::InNode(id, attrs), "node") => {
                            let idx = nodes.len();
                            node_ids.insert(id.clone(), idx);
                            nodes.push((id, attrs));
                            State::InGraph
                        }
                        (State::InEdge(src, tgt, attrs), "edge") => {
                            edges.push((src, tgt, attrs));
                            State::InGraph
                        }
                        (State::InGraph, "graph") => State::InGraphMl,
                        (State::InGraphMl, "graphml") => State::Start,
                        (s, _) => s,
                    };
                }
                _ => {}
            }
        }

        // Build the graph
        if is_directed {
            let mut graph: DiGraph<N, E> = DiGraph::new();

            // Add nodes
            let node_indices: Vec<_> = nodes
                .iter()
                .map(|(_, attrs)| {
                    let weight = if let Some(ref parser) = self.node_parser {
                        parser(attrs)
                    } else {
                        N::default()
                    };
                    graph.add_node(weight)
                })
                .collect();

            // Add edges
            for (src, tgt, attrs) in edges {
                let src_idx = node_ids
                    .get(&src)
                    .ok_or_else(|| GraphMlError::MissingNode(src.clone()))?;
                let tgt_idx = node_ids
                    .get(&tgt)
                    .ok_or_else(|| GraphMlError::MissingNode(tgt.clone()))?;

                let weight = if let Some(ref parser) = self.edge_parser {
                    parser(&attrs)
                } else {
                    E::default()
                };

                graph.add_edge(node_indices[*src_idx], node_indices[*tgt_idx], weight);
            }

            Ok(ParsedGraph::Directed(graph))
        } else {
            let mut graph: UnGraph<N, E> = UnGraph::new_undirected();

            // Add nodes
            let node_indices: Vec<_> = nodes
                .iter()
                .map(|(_, attrs)| {
                    let weight = if let Some(ref parser) = self.node_parser {
                        parser(attrs)
                    } else {
                        N::default()
                    };
                    graph.add_node(weight)
                })
                .collect();

            // Add edges
            for (src, tgt, attrs) in edges {
                let src_idx = node_ids
                    .get(&src)
                    .ok_or_else(|| GraphMlError::MissingNode(src.clone()))?;
                let tgt_idx = node_ids
                    .get(&tgt)
                    .ok_or_else(|| GraphMlError::MissingNode(tgt.clone()))?;

                let weight = if let Some(ref parser) = self.edge_parser {
                    parser(&attrs)
                } else {
                    E::default()
                };

                graph.add_edge(node_indices[*src_idx], node_indices[*tgt_idx], weight);
            }

            Ok(ParsedGraph::Undirected(graph))
        }
    }
}

/// Internal structure for storing key definitions from GraphML.
#[derive(Debug, Clone)]
struct KeyDef {
    #[allow(dead_code)]
    id: String,
    #[allow(dead_code)]
    for_: String,
    #[allow(dead_code)]
    attr_name: String,
    #[allow(dead_code)]
    attr_type: String,
}
