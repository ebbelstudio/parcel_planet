//! Command line options of `pp-client`.

use std::path::PathBuf;
use ui_kit::UiInput;

#[derive(Clone, Debug)]
pub struct Args {
    pub language: String,
    pub scale: f32,
    pub width: u32,
    pub height: u32,
    pub hidden: bool,
    pub inputs: Vec<UiInput>,
    pub ui_tree: Option<PathBuf>,
    pub screenshot: Option<PathBuf>,
    pub exit: bool,
    /// Open the control port of the test interface on 127.0.0.1 (0 = free port).
    pub control_port: Option<u16>,
    pub logs_dir: PathBuf,
    pub crashes_dir: PathBuf,
    /// `world` (3D city of a local game, default), `gallery` (UI components) or
    /// `figures` (animation gallery).
    pub view: View,
    pub seed: u64,
    pub setup: String,
    pub city: Option<u64>,
    /// Citizens of the new game instead of the setup's number (bigger cities get a centre).
    pub citizens: Option<u32>,
    /// Firms of the new game: the player plus competitors for the ranking.
    pub firms: u32,
    /// Animation gallery: this many walking figures instead of the clip grid (load test).
    pub crowd: Option<u32>,
    /// World view: draw the shipment chain from this fixture instead of the game.
    pub chain_fixture: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    World,
    Gallery,
    /// Animation gallery: every clip on a few figures.
    Figures,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            language: "de".into(),
            scale: 1.0,
            width: 1920,
            height: 1080,
            hidden: false,
            inputs: Vec::new(),
            ui_tree: None,
            screenshot: None,
            exit: false,
            control_port: None,
            logs_dir: "logs".into(),
            crashes_dir: "crashes".into(),
            view: View::World,
            seed: 1,
            setup: "standard".into(),
            city: None,
            citizens: None,
            firms: 4,
            crowd: None,
            chain_fixture: None,
        }
    }
}

impl Args {
    pub fn parse(mut it: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut a = Self::default();
        while let Some(flag) = it.next() {
            let mut value = || it.next().ok_or_else(|| format!("{flag} needs a value"));
            match flag.as_str() {
                "--lang" => a.language = value()?,
                "--scale" => a.scale = value()?.parse().map_err(|e| format!("--scale: {e}"))?,
                "--size" => {
                    let v = value()?;
                    let (w, h) = v.split_once('x').ok_or("--size WxH")?;
                    a.width = w.parse().map_err(|e| format!("--size: {e}"))?;
                    a.height = h.parse().map_err(|e| format!("--size: {e}"))?;
                }
                "--hidden" => a.hidden = true,
                "--input" => a
                    .inputs
                    .push(serde_json::from_str(&value()?).map_err(|e| format!("--input: {e}"))?),
                "--ui-tree" => a.ui_tree = Some(value()?.into()),
                "--screenshot" => a.screenshot = Some(value()?.into()),
                "--exit" => a.exit = true,
                "--control-port" => {
                    a.control_port = Some(
                        value()?
                            .parse()
                            .map_err(|e| format!("--control-port: {e}"))?,
                    )
                }
                "--logs-dir" => a.logs_dir = value()?.into(),
                "--crashes-dir" => a.crashes_dir = value()?.into(),
                "--view" => {
                    a.view = match value()?.as_str() {
                        "world" => View::World,
                        "gallery" => View::Gallery,
                        "figures" => View::Figures,
                        other => return Err(format!("--view: world, gallery or figures, not {other}")),
                    }
                }
                "--seed" => a.seed = value()?.parse().map_err(|e| format!("--seed: {e}"))?,
                "--setup" => a.setup = value()?,
                "--city" => {
                    a.city = Some(value()?.parse().map_err(|e| format!("--city: {e}"))?)
                }
                "--citizens" => {
                    a.citizens = Some(value()?.parse().map_err(|e| format!("--citizens: {e}"))?)
                }
                "--firms" => {
                    a.firms = value()?.parse().map_err(|e| format!("--firms: {e}"))?;
                    if a.firms == 0 {
                        return Err("--firms: at least the player's firm is needed".into());
                    }
                }
                "--crowd" => a.crowd = Some(value()?.parse().map_err(|e| format!("--crowd: {e}"))?),
                "--chain-fixture" => a.chain_fixture = Some(value()?.into()),
                other => return Err(format!("unknown option {other}")),
            }
        }
        if a.hidden && a.screenshot.is_some() {
            // macOS does not draw a hidden window, the PNG would be black.
            return Err("E-CLIENT-0006: --screenshot needs a visible window, drop --hidden".into());
        }
        Ok(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_screenshot_of_hidden_window() {
        let err = Args::parse(
            ["--hidden", "--screenshot", "x.png"]
                .into_iter()
                .map(String::from),
        )
        .unwrap_err();
        assert!(err.starts_with("E-CLIENT-0006"), "{err}");
        assert!(Args::parse(["--hidden", "--exit"].into_iter().map(String::from)).is_ok());
    }

    #[test]
    fn parses_script_options() {
        let a = Args::parse(
            [
                "--lang",
                "en",
                "--input",
                r#"{"action":"click","id":"gallery.buttons.primary"}"#,
                "--size",
                "1280x720",
                "--exit",
                "--control-port",
                "7878",
                "--view",
                "gallery",
                "--seed",
                "9",
                "--city",
                "2",
                "--citizens",
                "20000",
                "--firms",
                "6",
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        assert_eq!(a.language, "en");
        assert_eq!(a.citizens, Some(20000));
        assert_eq!(a.firms, 6);
        assert!(Args::parse(["--firms", "0"].into_iter().map(String::from)).is_err());
        assert_eq!(a.inputs.len(), 1);
        assert_eq!((a.width, a.height), (1280, 720));
        assert!(a.exit);
        assert_eq!(a.control_port, Some(7878));
        assert_eq!(a.view, View::Gallery);
        assert_eq!((a.seed, a.city), (9, Some(2)));
        assert_eq!(Args::default().view, View::World);
        assert!(Args::parse(["--view", "globe"].into_iter().map(String::from)).is_err());
        assert!(Args::parse(["--bogus".to_string()].into_iter()).is_err());
        assert!(Args::parse(["--input".to_string(), "{}".to_string()].into_iter()).is_err());
    }
}
