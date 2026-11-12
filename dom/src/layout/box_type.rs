use crate::style::StyledNode;

#[derive(Clone, Debug)]
pub enum BoxType {
    Block(StyledNode),
    Inline(StyledNode),
    TableCaption(StyledNode),
    Table(StyledNode),
    TableHeaderGroup(StyledNode),
    TableRowGroup(StyledNode),
    TableRow(StyledNode),
    TableCell(StyledNode),
    TableFooterGroup(StyledNode),
    Anonymous,
}

impl BoxType {
    pub fn tag_name(&self) -> Option<&str> {
        match self {
            Self::Block(node)
            | Self::Inline(node)
            | Self::Table(node)
            | Self::TableCaption(node)
            | Self::TableHeaderGroup(node)
            | Self::TableRowGroup(node)
            | Self::TableRow(node)
            | Self::TableCell(node)
            | Self::TableFooterGroup(node) => node.tag_name(),
            Self::Anonymous => None,
        }
    }

    pub fn get_attribute(&self, attr: &str) -> Option<&str> {
        match self {
            Self::Block(node)
            | Self::Inline(node)
            | Self::Table(node)
            | Self::TableCaption(node)
            | Self::TableHeaderGroup(node)
            | Self::TableRowGroup(node)
            | Self::TableRow(node)
            | Self::TableCell(node)
            | Self::TableFooterGroup(node) => node.get_attribute(attr),
            Self::Anonymous => None,
        }
    }
}
