use crate::Result;
use serde_json::{Value, json};

fn bounds(raw: &str) -> Option<[u32; 4]> {
    let (a, b) = raw.strip_prefix('[')?.strip_suffix(']')?.split_once("][")?;
    let (x, y) = a.split_once(',')?;
    let (r, d) = b.split_once(',')?;
    let n = [
        x.parse().ok()?,
        y.parse().ok()?,
        r.parse().ok()?,
        d.parse().ok()?,
    ];
    (n[0] < n[2] && n[1] < n[3]).then_some(n)
}

pub fn inspect(raw: &str) -> Result<Value> {
    let start = raw
        .find("<hierarchy")
        .ok_or("No UI hierarchy from Android")?;
    let end = raw[start..]
        .find("</hierarchy>")
        .ok_or("Incomplete UI hierarchy")?;
    let xml = &raw[start..start + end + "</hierarchy>".len()];
    let doc = roxmltree::Document::parse(xml)?;
    let mut nodes = Vec::new();
    for node in doc.descendants().filter(|n| n.has_tag_name("node")) {
        let attr = |key: &str| node.attribute(key).unwrap_or("");
        let password = attr("password") == "true";
        let label = if password {
            "[redacted]"
        } else if attr("text").is_empty() {
            attr("content-desc")
        } else {
            attr("text")
        };
        let id = attr("resource-id");
        let clickable = attr("clickable") == "true";
        if label.is_empty() && !clickable && id.is_empty() {
            continue;
        }
        nodes.push(json!({"label":label,"id":id,"role":attr("class").rsplit('.').next(),
            "enabled":attr("enabled")=="true","clickable":clickable,"bounds":bounds(attr("bounds"))}));
    }
    Ok(json!({"nodes":nodes}))
}

pub fn target(tree: &Value, key: &str) -> Result<(u32, u32)> {
    if key.is_empty() {
        return Err("Empty selector".into());
    }
    let mut matches = tree["nodes"]
        .as_array()
        .ok_or("Invalid tree")?
        .iter()
        .filter(|n| {
            n["enabled"] == true
                && n["label"] != "[redacted]"
                && (n["label"] == key || n["id"] == key)
        });
    let node = matches.next().ok_or("No enabled match")?;
    if matches.next().is_some() {
        return Err("Ambiguous selector".into());
    }
    let [x, y, r, d]: [u32; 4] = serde_json::from_value(node["bounds"].clone())?;
    Ok((x + (r - x) / 2, y + (d - y) / 2))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn android_output() {
        let tree = inspect(include_str!("../demo.xml")).unwrap();
        assert_eq!(target(&tree, "Continue").unwrap(), (360, 760));
        assert_eq!(target(&tree, "demo:id/go").unwrap(), (360, 760));
        assert!(!tree.to_string().contains("example-secret"));
        assert!(target(&tree, "Back").is_err());
    }
    #[test]
    fn duplicates() {
        let raw = include_str!("../demo.xml")
            .replace("Back", "Continue")
            .replace("false", "true")
            .replace("password=\"true\"", "password=\"false\"");
        assert!(target(&inspect(&raw).unwrap(), "Continue").is_err());
    }
    #[test]
    fn malformed() {
        assert!(inspect("error").is_err());
        assert!(inspect("<hierarchy>").is_err());
        assert!(bounds("[2,4][1,1]").is_none());
    }
}
