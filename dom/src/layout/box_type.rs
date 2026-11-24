use crate::style::StyledNode;

#[derive(Clone, Debug)]
pub enum BoxType {
    Block(StyledNode),
    Inline(StyledNode),
    InlineBlock(StyledNode),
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
    pub fn get_tag_name(&self) -> Option<&str> {
        self.get_styled_node()?.tag_name()
    }

    pub fn get_text(&self) -> Option<&str> {
        self.get_styled_node()?.text()
    }

    pub fn get_attribute(&self, attr: &str) -> Option<&str> {
        self.get_styled_node()?.get_attribute(attr)
    }

    fn get_styled_node(&self) -> Option<&StyledNode> {
        match self {
            Self::Block(node)
            | Self::Inline(node)
            | Self::InlineBlock(node)
            | Self::Table(node)
            | Self::TableCaption(node)
            | Self::TableHeaderGroup(node)
            | Self::TableRowGroup(node)
            | Self::TableRow(node)
            | Self::TableCell(node)
            | Self::TableFooterGroup(node) => Some(node),
            Self::Anonymous => None,
        }
    }
}
