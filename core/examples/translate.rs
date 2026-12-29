//! translate <dir of the models> <auto|english|hindi|hinglish> [said] < lines
use lafz_core::{compose::*, format::*};
use std::io::BufRead;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let tr = Translator::new(a[1].as_ref());
    let script = match a[2].as_str() { "english" => Script::English, "hindi" => Script::Hindi, "hinglish" => Script::Hinglish, _ => Script::Auto };
    let o = Options { script, ..Default::default() };
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        let t = std::time::Instant::now();
        let r = if a.len() > 3 { dictation(&l, &o, &tr).text } else { convert(&l, script, &o, &tr).unwrap_or("no models".into()) };
        println!("{l}\n    {r}   [{} ms]", t.elapsed().as_millis());
    }
}
