const GET_METHOD: &str = "GET";
const POST_METHOD: &str = "POST";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Method {
    Get,
    Post,
}

impl Method {
    pub fn value(&self) -> &str {
        match self {
            Self::Get => GET_METHOD,
            Self::Post => POST_METHOD,
        }
    }
}

impl std::fmt::Display for Method {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.value())
    }
}
