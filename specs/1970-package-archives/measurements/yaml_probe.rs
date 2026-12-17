use std::io::Read;
fn main() {
    for path in std::env::args().skip(1) {
        let mut gz = flate2::read::GzDecoder::new(std::fs::File::open(&path).unwrap());
        let mut s = String::new();
        gz.read_to_string(&mut s).unwrap();
        let v: serde_yaml::Value = serde_yaml::from_str(&s).unwrap();
        let m = match v { serde_yaml::Value::Tagged(t) => { print!("top tag {} ", t.tag); t.value } other => other };
        let name = m.get("name").and_then(|n| n.as_str()).map(str::to_string);
        let version = match m.get("version") {
            Some(serde_yaml::Value::Tagged(t)) => t.value.get("version").and_then(|v| v.as_str().map(str::to_string)),
            Some(other) => other.as_str().map(str::to_string),
            None => None,
        };
        println!("{path}: name={name:?} version={version:?} platform={:?}", m.get("platform").and_then(|p| p.as_str()));
    }
}
