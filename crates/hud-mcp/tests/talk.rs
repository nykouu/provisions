//! Talks to the server the way an AI app would.

use std::fs;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use hud_core::save::Backups;
use hud_core::Hud;
use hud_mcp::{link, Effect, Server};
use serde_json::{json, Value};

const LAYOUT: &str = "r\n{\n\tHudPlayerStatus\n\t{\n\t\twide\tf0\n\t\ttall\t480\n\t}\n}\n";
const HEALTH: &str = "r\n{\n\tHudPlayerHealth\n\t{\n\t\txpos\t10\n\t\typos\tr100\n\t\twide\t200\n\t\ttall\t90\n\t}\n\
    \tPlayerStatusHealthValue\n\t{\n\t\tControlName\tCExLabel\n\t\txpos\t20\n\t\typos\t20\n\t\twide\t50\n\t\ttall\t20\n\
    \t\tfont\tBig\n\t\tlabelText\t%Health%\n\t}\n}\n";
const SCHEME: &str = "Scheme { Fonts { Big { 1 { name Verdana tall 20 } } } }";

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("provisions-mcp-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        for (file, text) in [
            ("tf/gameinfo.txt", ""),
            ("tf/scripts/hudlayout.res", LAYOUT),
            ("tf/resource/ui/hudplayerhealth.res", HEALTH),
            ("tf/resource/clientscheme.res", SCHEME),
            ("tf/cfg/config.cfg", "cl_hud_minmode \"1\""),
            ("tf/custom/other/info.vdf", "other { ui_version 3 }"),
            ("tf/custom/other/scripts/hudlayout.res", LAYOUT),
        ] {
            let file = path.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        Self(path)
    }

    fn server(&self) -> Server {
        Server {
            game: Some(self.0.join("tf")),
            backups: Backups::new(self.0.join("backups")),
            now: || "now".to_owned(),
            windowed: false,
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ask(method: &str, params: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params }).to_string()
}

fn tool(name: &str, arguments: Value) -> String {
    ask(
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
    )
}

struct Talk {
    server: Server,
    hud: Option<Hud>,
    effect: Effect,
}

impl Talk {
    fn say(&mut self, message: &str) -> Value {
        let (answer, effect) = self.server.handle(message, &mut self.hud);
        self.effect = effect;
        serde_json::from_str(&answer.unwrap()).unwrap()
    }

    /// The words of an answer, and whether it's an error.
    fn call(&mut self, name: &str, arguments: Value) -> (String, bool) {
        let answer = self.say(&tool(name, arguments));
        let result = &answer["result"];
        let words = result["content"][0]["text"].as_str().unwrap_or_default();
        (words.to_owned(), result["isError"] == true)
    }
}

#[test]
fn it_speaks_the_protocol() {
    let place = Place::new("protocol");
    let mut talk = Talk {
        server: place.server(),
        hud: None,
        effect: Effect::default(),
    };
    let hello = talk.say(&ask(
        "initialize",
        json!({ "protocolVersion": "2025-03-26" }),
    ));
    assert_eq!(hello["id"], 7);
    assert_eq!(hello["result"]["protocolVersion"], "2025-03-26");
    let newer = talk.say(&ask(
        "initialize",
        json!({ "protocolVersion": "2099-01-01" }),
    ));
    assert_eq!(newer["result"]["protocolVersion"], "2025-06-18");
    let tools = talk.say(&ask("tools/list", json!({})));
    for tool in tools["result"]["tools"].as_array().unwrap() {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        let properties = &tool["inputSchema"]["properties"];
        for need in tool["inputSchema"]["required"].as_array().unwrap() {
            assert!(properties.get(need.as_str().unwrap()).is_some(), "{tool}");
        }
    }
    let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string();
    assert!(talk.server.handle(&note, &mut None).0.is_none());
    assert_eq!(talk.say("nonsense")["error"]["code"], -32700);
    assert_eq!(
        talk.say(&ask("resources/list", json!({})))["error"]["code"],
        -32601
    );
    assert_eq!(talk.say(&tool("fly", json!({})))["error"]["code"], -32602);
}

#[test]
fn a_hud_can_be_made_from_start_to_finish() {
    let place = Place::new("whole");
    let mut talk = Talk {
        server: place.server(),
        hud: None,
        effect: Effect::default(),
    };
    assert!(
        talk.call("list_elements", json!({ "screen": "main-hud" }))
            .1
    );
    assert!(talk.call("open_hud", json!({ "name": "../../etc" })).1);
    let (words, _) = talk.call("open_hud", json!({ "name": "default" }));
    assert!(words.contains("compact"), "{words}");
    assert!(talk.effect.opened);

    let small = json!({ "screen": "main-hud", "width": 640, "height": 480 });
    let with = |more: Value| {
        let mut all = small.clone();
        all.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        all
    };
    let id = "hudplayerstatus/hudplayerhealth";
    let (words, _) = talk.call("list_elements", with(json!({ "inside": id })));
    assert!(
        words.contains("[30, 400, 50, 20]") && words.contains("\"200\""),
        "{words}"
    );
    let (words, failed) = talk.call(
        "move_element",
        with(json!({ "id": id, "left": 50, "top": 300 })),
    );
    assert!(!failed && words.contains("[50, 300, 50, 20]"), "{words}");
    assert!(talk.effect.changed);
    let (words, _) = talk.call(
        "move_element",
        with(json!({ "id": id, "left": 50, "top": 300, "new_width": 100, "new_height": 40 })),
    );
    assert!(words.contains("[50, 300, 100, 40]"), "{words}");
    let picture = talk.say(&tool("see_screen", small.clone()));
    assert_eq!(picture["result"]["content"][0]["mimeType"], "image/png");

    // Nothing gets lost by opening another one.
    assert!(talk.call("open_hud", json!({ "name": "other" })).1);
    assert!(talk.call("use_in_tf2", json!({})).1);
    assert!(talk.call("save_hud", json!({})).1);
    let (words, failed) = talk.call("save_hud", json!({ "name": "Robot" }));
    assert!(!failed, "{words}");
    let custom = place.0.join("tf/custom");
    let saved = fs::read_to_string(custom.join("robot/resource/ui/hudplayerhealth.res")).unwrap();
    assert!(saved.contains("xpos_minmode"), "{saved}");
    let (words, _) = talk.call("use_in_tf2", json!({}));
    assert!(words.contains("Turned off: other"), "{words}");
    assert!(place.0.join("tf/custom_off/other/info.vdf").is_file());
    assert!(
        talk.call("write_file", json!({ "path": "../x.res", "text": "" }))
            .1
    );
}

#[test]
fn the_window_is_used_while_it_is_open() {
    let place = Place::new("window");
    let data = place.0.join("data");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_there = Arc::clone(&seen);
    let window = link::listen(&data, move |message| {
        seen_there.lock().unwrap().push(message.to_owned());
        message
            .contains("\"id\"")
            .then(|| "{\"from\":\"window\"}".to_owned())
    })
    .unwrap();
    let serve = |messages: &str| {
        let mut output = Vec::new();
        link::serve(
            &data,
            &place.server(),
            BufReader::new(messages.as_bytes()),
            &mut output,
        )
        .unwrap();
        String::from_utf8(output).unwrap()
    };
    let ping = ask("ping", json!({}));
    let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    let answers = serve(&format!("{note}\n{ping}\n\n{ping}\n"));
    assert_eq!(answers, "{\"from\":\"window\"}\n".repeat(2));
    assert_eq!(seen.lock().unwrap().len(), 3);

    // A stranger doesn't know the secret.
    let file = data.join("window.json");
    let address: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    fs::write(
        &file,
        json!({ "port": address["port"], "secret": "guess" }).to_string(),
    )
    .unwrap();
    assert!(serve(&format!("{ping}\n")).contains("\"result\":{}"));
    assert_eq!(seen.lock().unwrap().len(), 3);

    drop(window);
    assert!(!file.exists());
    assert!(serve(&format!("{ping}\n")).contains("\"result\":{}"));
}
