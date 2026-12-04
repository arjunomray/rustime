use crate::services::clock::SessionType;

const SESSION_ART: &str = r#"
 ______________
||            ||
||            ||
||            ||
||            ||
||____________||
|______________|        /| ､      
 \\############\\      (°､ ｡ 7    
  \\############\\      |､  ~ヽ   
   \      ____    \     じしf_,)〳
    \_____\___\____\
"#;

const BREAK_ART: &str = r#"
        /| ､      
Zzz~   (~､ ~ 7    
        |､  ~ヽ   
        じしf_,)〳
"#;

pub fn art_for(session_type: SessionType) -> &'static str {
    match session_type {
        SessionType::Session => SESSION_ART,
        SessionType::Break => BREAK_ART,
    }
}

pub fn render_art(session_type: SessionType) {
    println!("{}", art_for(session_type));
}
