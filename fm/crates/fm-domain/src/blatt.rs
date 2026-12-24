//! Which sheet of marks: a Gebiet has one per task, so what is distributed and what is collected never overwrite each other. The sheet of the task
//! a Gebiet was drawn for is named like the Gebiet itself; the second one (collecting in a Gebiet that is also distributed in) carries a suffix
//! no id can contain. Which sheets a Gebiet has, and what task each is, is for the [`Gebiet`](crate::Gebiet) to say.
use fm_rights::GebietId;
use serde::{Deserialize, Serialize};

const SECOND: &str = "!e";

/// The name of one sheet. Written as one string, so it can be a key wherever a Gebiet can.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct BlattId {
    pub gebiet: GebietId,
    second: bool,
}

impl BlattId {
    /// The sheet of the task the Gebiet was drawn for.
    pub fn own(gebiet: &GebietId) -> BlattId {
        BlattId { gebiet: gebiet.clone(), second: false }
    }
    /// The sheet of the other task.
    pub(crate) fn second(gebiet: &GebietId) -> BlattId {
        BlattId { gebiet: gebiet.clone(), second: true }
    }
    pub fn is_own(&self) -> bool {
        !self.second
    }
}

impl From<String> for BlattId {
    fn from(text: String) -> BlattId {
        match text.strip_suffix(SECOND) {
            Some(gebiet) => BlattId { gebiet: GebietId::new(gebiet), second: true },
            None => BlattId { gebiet: GebietId::new(text), second: false },
        }
    }
}

impl From<BlattId> for String {
    fn from(blatt: BlattId) -> String {
        blatt.to_string()
    }
}

impl std::fmt::Display for BlattId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.gebiet, if self.second { SECOND } else { "" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_is_named_like_its_gebiet_or_with_a_suffix_no_id_can_have() {
        let g = GebietId::new("g1");
        for (blatt, text) in [(BlattId::own(&g), "\"g1\""), (BlattId::second(&g), "\"g1!e\"")] {
            assert_eq!(serde_json::to_string(&blatt).unwrap(), text);
            assert_eq!(serde_json::from_str::<BlattId>(text).unwrap(), blatt);
        }
        assert!(!crate::judge::validate::is_id("g1!e"), "no Gebiet can take the name of another one's second sheet");
    }
}
