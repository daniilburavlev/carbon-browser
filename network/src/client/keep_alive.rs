const TIMEOUT: &str = "timeout";
const MAX: &str = "max";

pub(crate) struct KeepAlive {
    pub(crate) timeout: i32,
    pub(crate) max: i32,
}

impl KeepAlive {
    pub fn parse(value: &str) -> Option<Self> {
        let split: Vec<&str> = value.splitn(2, ',').map(|v| v.trim()).collect();
        if split.is_empty() {
            return None;
        }
        let mut timeout = -1;
        let mut max = -1;
        for s in split {
            let parts: Vec<&str> = s.splitn(2, '=').map(|v| v.trim()).collect();
            if parts.len() < 2 {
                continue;
            }
            let key = parts[0].to_lowercase();
            let Ok(value) = parts[1].parse::<i32>() else {
                continue;
            };
            if key == TIMEOUT {
                timeout = value;
            } else if key == MAX {
                max = value;
            }
        }
        if timeout == -1 && max == -1 {
            return None;
        }
        Some(Self { timeout, max })
    }
}
