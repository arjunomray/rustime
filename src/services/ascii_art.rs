use crate::services::clock::SessionType;

const SESSION_ART: &str = concat!(
    " ______________\n",
    "||            ||\n",
    "||            ||\n",
    "||            ||\n",
    "||            ||\n",
    "||____________||\n",
    "|______________|        /| ､\n",
    " \\\\############\\\\      (°､ ｡ 7\n",
    "  \\\\############\\\\      |､  ~ヽ\n",
    "   \\      ____    \\     じしf_,)〳\n",
    "    \\_____\\___\\____\\",
);

const BREAK_ART: &str = concat!(
    "        /| ､\n",
    "Zzz~   (~､ ~ 7\n",
    "        |､  ~ヽ\n",
    "        じしf_,)〳",
);

pub fn art_for(session_type: SessionType) -> &'static str {
    match session_type {
        SessionType::Session => SESSION_ART,
        SessionType::Break => BREAK_ART,
    }
}
