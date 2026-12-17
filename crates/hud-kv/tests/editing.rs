//! Edits must change what was asked for and leave every other byte alone.

use hud_kv::{DirectiveKind, Document, EditError, NodeId, ProblemKind};

const AMMO: &str = r#"// My ammo panel
#base "hudammoweapons_base.res"

"Resource/UI/HudAmmoWeapons.res"
{
	"AmmoInClip"
	{
		"ControlName"	"CExLabel"
		xpos			c-50	// bare words are fine
		"xpos_minmode"	"r85"	[$WIN32]
		"labelText"		"%Ammo%"
	}
	"Shadow" [!$X360]
	{
	}
}
"#;

fn doc(text: &str) -> Document {
    Document::parse(text)
}

fn text(doc: &Document) -> String {
    String::from_utf8(doc.to_bytes()).unwrap()
}

fn clip(doc: &Document) -> NodeId {
    doc.find(&["Resource/UI/HudAmmoWeapons.res", "AmmoInClip"])
        .unwrap()
}

#[test]
fn reads_structure() {
    let d = doc(AMMO);
    assert!(d.problems().is_empty());
    assert_eq!(d.directives()[0].kind, DirectiveKind::Base);
    assert_eq!(d.directives()[0].path, "hudammoweapons_base.res");
    assert_eq!(d.directives()[0].line, 2);
    let xpos = d.child(clip(&d), "XPOS").unwrap();
    assert_eq!(d.value(xpos).unwrap(), "c-50");
    assert_eq!(d.line(xpos), 9);
    let minmode = d.child(clip(&d), "xpos_minmode").unwrap();
    assert_eq!(d.condition(minmode).unwrap(), "[$WIN32]");
    let shadow = d
        .find(&["resource/ui/hudammoweapons.res", "shadow"])
        .unwrap();
    assert_eq!(d.condition(shadow).unwrap(), "[!$X360]");
    assert!(d.is_block(shadow));
}

#[test]
fn changing_a_value_changes_only_that_value() {
    let mut d = doc(AMMO);
    let xpos = d.child(clip(&d), "xpos").unwrap();
    d.set_value(xpos, "c-37").unwrap();
    assert_eq!(text(&d), AMMO.replace("c-50", "c-37"));
    d.set_value(xpos, "c-50").unwrap();
    assert_eq!(text(&d), AMMO);
}

#[test]
fn bare_values_gain_quotes_only_when_needed() {
    for value in ["two words", "", "[x]", "//x", "{"] {
        let mut d = doc("a { b c }");
        let b = d.find(&["a", "b"]).unwrap();
        d.set_value(b, value).unwrap();
        assert_eq!(text(&d), format!("a {{ b \"{value}\" }}"));
        assert_eq!(d.value(b).unwrap(), value);
    }
}

#[test]
fn refuses_what_the_format_cannot_hold() {
    let mut d = doc(AMMO);
    let clip = clip(&d);
    let xpos = d.child(clip, "xpos").unwrap();
    assert_eq!(
        d.set_value(xpos, "say \"hi\""),
        Err(EditError::ContainsQuote)
    );
    assert_eq!(d.set_value(clip, "1"), Err(EditError::NotAValue));
    assert_eq!(d.add_value(xpos, "a", "b"), Err(EditError::NotABlock));
    assert_eq!(d.add_value(clip, "", "b"), Err(EditError::EmptyKey));
    assert_eq!(text(&d), AMMO);
}

#[test]
fn added_settings_match_their_neighbours() {
    let mut d = doc(AMMO);
    let added = d.add_value(clip(&d), "wide", "55").unwrap();
    assert_eq!(d.key(added), "wide");
    assert_eq!(d.value(added).unwrap(), "55");
    assert_eq!(
        text(&d),
        AMMO.replace("\"%Ammo%\"\n", "\"%Ammo%\"\n\t\t\"wide\"\t\t\"55\"\n")
    );
}

#[test]
fn adds_to_empty_and_one_line_blocks() {
    let mut d = doc(AMMO);
    let shadow = d
        .find(&["Resource/UI/HudAmmoWeapons.res", "Shadow"])
        .unwrap();
    d.add_value(shadow, "visible", "0").unwrap();
    assert!(text(&d).contains("\t{\n\t\t\"visible\"\t\t\"0\"\n\t}\n"));

    let mut d = doc("\"a\"\r\n{\r\n\t\"b\" { }\r\n}\r\n");
    let b = d.find(&["a", "b"]).unwrap();
    d.add_value(b, "c", "1").unwrap();
    assert_eq!(
        text(&d),
        "\"a\"\r\n{\r\n\t\"b\" {\r\n\t\t\"c\"\t\t\"1\"\r\n\t}\r\n}\r\n"
    );
}

#[test]
fn added_id_is_right_with_nested_blocks() {
    let mut d = doc("a\n{\n\tb\n\t{\n\t\tc 1\n\t}\n}\nz\n{\n}\n");
    let a = d.find(&["a"]).unwrap();
    let added = d.add_value(a, "d", "2").unwrap();
    assert_eq!(d.key(added), "d");
    assert_eq!(d.parent(added), Some(a));
}

#[test]
fn a_comment_cannot_swallow_an_addition() {
    let mut d = doc("a { b c // note }\n}");
    let a = d.find(&["a"]).unwrap();
    let added = d.add_value(a, "d", "1").unwrap();
    assert_eq!(d.value(added).unwrap(), "1");
    assert!(text(&d).contains("// note }"));
}

#[test]
fn removing_takes_the_whole_line() {
    let mut d = doc(AMMO);
    let xpos = d.child(clip(&d), "xpos").unwrap();
    d.remove(xpos).unwrap();
    assert_eq!(
        text(&d),
        AMMO.replace("\t\txpos\t\t\tc-50\t// bare words are fine\n", "")
    );

    let mut d = doc("a { b 1 c 2 }");
    let b = d.find(&["a", "b"]).unwrap();
    d.remove(b).unwrap();
    assert_eq!(text(&d), "a {  c 2 }");
}

#[test]
fn adding_then_removing_restores_the_file() {
    let mut d = doc(AMMO);
    let added = d.add_value(clip(&d), "tall", "40").unwrap();
    d.remove(added).unwrap();
    assert_eq!(text(&d), AMMO);
}

#[test]
fn damaged_files_still_open_and_save() {
    let cases = [
        ("a { b c", ProblemKind::UnclosedBlock),
        ("a { b c } }", ProblemKind::ExtraClosingBrace),
        ("a { b \"c }", ProblemKind::UnclosedQuote),
        ("a { b }", ProblemKind::MissingValue),
        ("{ b c }", ProblemKind::UnnamedBlock),
        ("a b", ProblemKind::ValueOutsideBlock),
    ];
    for (source, kind) in cases {
        let d = doc(source);
        assert!(d.problems().iter().any(|p| p.kind == kind), "{source}");
        assert_eq!(text(&d), source);
    }
}

#[test]
fn utf16_and_odd_bytes_survive() {
    let mut utf16 = vec![0xFF, 0xFE];
    utf16.extend("a { b \"é\" }".encode_utf16().flat_map(u16::to_le_bytes));
    let mut d = Document::parse(utf16.clone());
    assert_eq!(d.to_bytes(), utf16);
    let b = d.find(&["a", "b"]).unwrap();
    assert_eq!(d.value(b).unwrap(), "é");
    d.set_value(b, "ü").unwrap();
    let mut expected = vec![0xFF, 0xFE];
    expected.extend("a { b \"ü\" }".encode_utf16().flat_map(u16::to_le_bytes));
    assert_eq!(d.to_bytes(), expected);

    // A Windows-1252 comment, which isn't valid UTF-8.
    let old = b"a { b 1 } // caf\xE9\r\n".to_vec();
    let mut d = Document::parse(old.clone());
    assert_eq!(d.to_bytes(), old);
    let b = d.find(&["a", "b"]).unwrap();
    d.set_value(b, "2").unwrap();
    assert_eq!(d.to_bytes(), b"a { b 2 } // caf\xE9\r\n");

    let bom = b"\xEF\xBB\xBFa { b 1 }".to_vec();
    let d = Document::parse(bom.clone());
    assert!(d.find(&["a", "b"]).is_some());
    assert_eq!(d.to_bytes(), bom);
}

#[test]
fn added_blocks_can_be_filled() {
    let mut doc = Document::parse("R\r\n{\r\n\tA\r\n\t{\r\n\t}\r\n}\r\n");
    let root = doc.roots().next().unwrap();
    let a = doc.child(root, "A").unwrap();
    let b = doc.add_block(root, "B").unwrap();
    doc.add_value(b, "x", "1").unwrap();
    // Adding earlier in the file moves later ids along.
    let added = doc.add_value(a, "y", "2").unwrap();
    let b = b.after_adding(added);
    assert_eq!(doc.key(b), "B");
    assert_eq!(doc.value(doc.child(b, "x").unwrap()).unwrap(), "1");
    let text = String::from_utf8(doc.to_bytes()).unwrap();
    assert_eq!(
        text,
        "R\r\n{\r\n\tA\r\n\t{\r\n\t\t\"y\"\t\t\"2\"\r\n\t}\r\n\
         \t\"B\"\r\n\t{\r\n\t\t\"x\"\t\t\"1\"\r\n\t}\r\n}\r\n"
    );
}

#[test]
fn files_that_only_build_on_others_get_a_block() {
    let mut doc = Document::parse("// mine\n#base \"other.res\"");
    let root = doc.first_root_or_add("Resource/UI/A.res").unwrap();
    doc.add_value(root, "x", "1").unwrap();
    assert_eq!(doc.first_root_or_add("B").unwrap(), root);
    assert_eq!(doc.directives().len(), 1);
    let text = String::from_utf8(doc.to_bytes()).unwrap();
    assert_eq!(
        text,
        "// mine\n#base \"other.res\"\n\n\"Resource/UI/A.res\"\n{\n\t\"x\"\t\t\"1\"\n}\n"
    );
}

#[test]
fn whole_blocks_are_the_same_as_one_by_one() {
    let start = "a\r\n{\r\n  b { }\r\n}\r\n";
    let inside = [
        ("1", [("name", "X"), ("tall", "9")]),
        ("2", [("name", "Y"), ("tall", "8")]),
    ];
    let mut slow = Document::parse(start);
    let root = slow.roots().next().unwrap();
    let font = slow.add_block(root, "Big").unwrap();
    for (key, values) in inside {
        let way = slow.add_block(font, key).unwrap();
        for (key, value) in values {
            slow.add_value(way, key, value).unwrap();
        }
    }
    let inside = inside.map(|(key, values)| {
        let values = values.map(|(k, v)| (k.to_owned(), v.to_owned()));
        (key.to_owned(), values.to_vec())
    });
    let mut fast = Document::parse(start);
    let root = fast.roots().next().unwrap();
    let font = fast.add_blocks(root, "Big", &inside).unwrap();
    assert_eq!(fast.key(font), "Big");
    let text = |doc: &Document| String::from_utf8(doc.to_bytes()).unwrap();
    assert_eq!(text(&fast), text(&slow));
    let bad = [("1".to_owned(), vec![("a".to_owned(), "\"".to_owned())])];
    assert!(fast.add_blocks(root, "Bad", &bad).is_err());
}
