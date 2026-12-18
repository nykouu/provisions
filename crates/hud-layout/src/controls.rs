//! Which of the game's controls can hold other controls.

/// Lower case, sorted. Anything else ignores blocks nested inside it, or uses
/// them for something other than panels.
const CONTAINERS: &[&str] = &[
    "cbasictraining_classdetailspanel",
    "cbasictraining_classpanel",
    "cbasictraining_classselectionpanel",
    "cblueprintpanel",
    "ccartviewitementry",
    "ccasualcriteriapanel",
    "ccommentarymodelpanel",
    "ccreditdisplaypanel",
    "ccreditspendpanel",
    "ccrossfadableimagepanel",
    "ccyclingadcontainerpanel",
    "cdashboardpartymember",
    "cdraggablescrollingpanel",
    "ceconitemdetailsrichtext",
    "cenemycountpanel",
    "cengydestroymenuitem",
    "ceventplaylistentry",
    "cexplanationpopup",
    "cexrichtext",
    "cexscrollingeditablepanel",
    "cinputproxypanel",
    "cinworldcurrencystatus",
    "citemmodelpanel",
    "cladderlobbyleaderboard",
    "cloadoutpresetpanel",
    "cmatchhistoryentrypanel",
    "cminipvprankpanel",
    "cmodelpanel",
    "cmodepanel",
    "cmodeselectionpanel",
    "cmousemessageforwardingpanel",
    "cmvmbombcarrierprogress",
    "cmvmbossprogressbar",
    "cmvmbossstatuspanel",
    "cmvmplayerticketstatuspanel",
    "cmvmscoreboardenemyinfo",
    "cmvmvictorymannupentry",
    "cmvmvictorymannuploot",
    "cmvmvictorymannuppanel",
    "cmvmvictorymannupplayertab",
    "cmvmvictorypanelcontainer",
    "cmvmwavelosspanel",
    "cnavigationpanel",
    "cnotificationspresentpanel",
    "cofflinepractice_mapselectionpanel",
    "cofflinepractice_modeselectionpanel",
    "cplaylistentry",
    "cpvprankpanel",
    "cquestmappanel",
    "cqueststatuspanel",
    "crepeatingcontainer",
    "creplaylistpanel",
    "crichtextwithscrollbarborders",
    "cscoreaccountpanel",
    "cscrollablelist",
    "cslideshowpanel",
    "csteamfriendslistpanel",
    "cstorepreviewclassicon",
    "cstorepreviewitemicon",
    "ctfbadgepanel",
    "ctfflagstatus",
    "ctffooter",
    "ctffreezepanelhealth",
    "ctfhudmannvsmachinescoreboard",
    "ctfitemcardpanel",
    "ctflayeredmapitempanel",
    "ctflayeredmappanel",
    "ctflocalplayerbadgepanel",
    "ctfmapstampsinfodialog",
    "ctfparticlepanel",
    "ctfplaylistpanel",
    "ctfstaticbadgepanel",
    "ctfvideopanel",
    "cvictorypanel",
    "cvictorysplash",
    "cwarlandingpanel",
    "cwarstandingpanel",
    "cwavecompletesummarypanel",
    "cwavestatuspanel",
    "editablepanel",
    "frame",
    "messagebox",
    "panellistpanel",
    "richtext",
    "roundinfooverlay",
];

pub(crate) fn is_container(control: &str) -> bool {
    CONTAINERS
        .binary_search(&control.to_ascii_lowercase().as_str())
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_is_sorted() {
        assert!(CONTAINERS.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(is_container("EditablePanel"));
        assert!(!is_container("CExLabel"));
    }
}
