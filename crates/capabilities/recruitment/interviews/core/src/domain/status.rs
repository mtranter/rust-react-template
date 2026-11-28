macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }

            pub fn parse(raw: &str) -> Option<Self> {
                match raw {
                    $($text => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

text_enum! {
    /// What sort of interview it is.
    InterviewKind {
        Phone => "phone",
        Video => "video",
        Onsite => "onsite",
        Technical => "technical",
        Final => "final",
    }
}

text_enum! {
    /// Where an interview stands: only a scheduled one can be moved or cancelled.
    InterviewStatus {
        Scheduled => "scheduled",
        Completed => "completed",
        Cancelled => "cancelled",
    }
}

text_enum! {
    /// How the candidate did, as the interviewers judged it.
    InterviewOutcome {
        Passed => "passed",
        Rejected => "rejected",
        OnHold => "on_hold",
    }
}
