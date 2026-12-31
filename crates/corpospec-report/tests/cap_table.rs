//! Exercise the real table layout whenever the PDF toolchain is installed.
use serde_json::json;
use std::{fs, process::Command};

#[test]
fn cap_table_keeps_issuers_and_dated_register_evidence_separate() {
    if Command::new("typst").arg("--version").output().is_err()
        || Command::new("pdftotext").arg("-v").output().is_err()
    {
        eprintln!("PDF text test needs Typst and pdftotext.");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("sections")).unwrap();
    fs::write(
        root.join("theme.typ"),
        include_str!("../template/theme.typ"),
    )
    .unwrap();
    fs::write(
        root.join("sections/cap-table.typ"),
        include_str!("../template/sections/cap-table.typ"),
    )
    .unwrap();
    fs::write(
        root.join("main.typ"),
        "#import \"sections/cap-table.typ\": render-cap-table\n#render-cap-table()",
    )
    .unwrap();
    let data = json!({"equity":{
        "stock_classes":[
            {"id":"class/a","name":"Common","entity":"entity/east","authorized_shares":7000},
            {"id":"class/b","name":"Common","entity":"entity/west","authorized_shares":8300}
        ],
        "shareholders":[{"entity":"entity/west","party":"entity/west","kind":"treasury",
            "holdings":[{"share_class":"class/b","units":40}]}],
        "stakeholders":[
            {"id":"holder/fund","organization_name":"The Fund","stock_holdings":[
                {"stock_class":"class/a","quantity":1250},{"stock_class":"class/b","quantity":2300}
            ]},
            {"id":"holder/registered","organization_name":"Registered owner","stock_holdings":[]}
        ],
        "share_registers":[
            {"entity":"entity/east","as_of":"2026-03-31","entries":[{"holder":"holder/registered","stock_class":"class/a","quantity":3900}]},
            {"entity":"entity/east","as_of":"2025-03-31","entries":[{"holder":"holder/registered","stock_class":"class/a","quantity":3400}]}
        ]
    }});
    fs::write(root.join("data.json"), data.to_string()).unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "main.typ"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let out = Command::new("pdftotext")
        .args(["-layout", "main.pdf", "-"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    for piece in [
        "Treasury",
        "1,250",
        "2,300",
        "2026-03-31",
        "3,900",
        "entity/east",
        "entity/west",
    ] {
        assert!(text.contains(piece), "Missing {piece}: {text}");
    }
    assert!(
        !text.contains("3,550") && !text.contains("3,400") && !text.contains(" 0 shares"),
        "{text}"
    );
}
