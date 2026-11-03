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
