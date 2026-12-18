//! Plain data: step kinds, variant state, lead status and the rows the book returns.

macro_rules! words {
    ($(#[$m:meta])* $name:ident { $($v:ident = $s:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub enum $name { $($v),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),+];
            pub fn as_str(self) -> &'static str {
                match self { $($name::$v => $s),+ }
            }
            pub fn parse(s: &str) -> Option<Self> {
                match s { $($s => Some($name::$v),)+ _ => None }
            }
        }
    };
}

words!(
    /// Step kinds in funnel order: a funnel's steps never go backwards.
    StepKind { Landing = "landing", Capture = "capture", ThankYou = "thank_you", Download = "download" }
);
words!(
    /// A variant is only assigned when live.
    VariantState { Draft = "draft", Live = "live" }
);
words!(
    /// Where a lead stands.
    LeadStatus { New = "new", Contacted = "contacted", Won = "won", Lost = "lost" }
);

/// One step of a funnel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub id: String,
    pub pos: i64,
    pub kind: StepKind,
}

/// One variant of a step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    pub id: String,
    pub label: String,
    pub weight: i64,
    pub state: VariantState,
}
