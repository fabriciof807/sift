//! Category vocabulary and the mapping from a model's free-form label to a
//! stable folder name. Keeping this closed is what stops an over-eager model
//! from creating a folder called "Miscellaneous Stuff 2".

use crate::model::FileKind;

pub const BASE_CATEGORIES: &[&str] = &[
    "Photos",
    "Nature",
    "Travel",
    "People",
    "Screenshots",
    "Scans",
    "Receipts",
    "Finance",
    "Contracts",
    "Work",
    "Notes",
    "Career",
    "Education",
    "Books",
    "Manuals",
    "Music",
    "Podcasts",
    "Audiobooks",
    "Videos",
    "Clips",
    "Other",
];

/// Synonyms the model (or a user) might produce, mapped to canonical spelling.
const SYNONYMS: &[(&str, &str)] = &[
    ("nature", "Nature"),
    ("landscape", "Nature"),
    ("outdoors", "Nature"),
    ("outdoor", "Nature"),
    ("wildlife", "Nature"),
    ("scenery", "Nature"),
    ("mountains", "Nature"),
    ("mountain", "Nature"),
    ("beach", "Nature"),
    ("forest", "Nature"),
    ("sky", "Nature"),
    ("travel", "Travel"),
    ("vacation", "Travel"),
    ("holiday", "Travel"),
    ("trip", "Travel"),
    ("tourism", "Travel"),
    ("people", "People"),
    ("person", "People"),
    ("portrait", "People"),
    ("portraits", "People"),
    ("family", "People"),
    ("friends", "People"),
    ("selfie", "People"),
    ("screenshot", "Screenshots"),
    ("screenshots", "Screenshots"),
    ("screen capture", "Screenshots"),
    ("screen", "Screenshots"),
    ("scan", "Scans"),
    ("scans", "Scans"),
    ("scanned", "Scans"),
    ("receipt", "Receipts"),
    ("receipts", "Receipts"),
    ("invoice", "Finance"),
    ("invoices", "Finance"),
    ("bill", "Finance"),
    ("bills", "Finance"),
    ("tax", "Finance"),
    ("taxes", "Finance"),
    ("bank", "Finance"),
    ("statement", "Finance"),
    ("financial", "Finance"),
    ("finance", "Finance"),
    ("boleto", "Finance"),
    ("fatura", "Finance"),
    ("nota fiscal", "Finance"),
    ("recibo", "Finance"),
    ("contract", "Contracts"),
    ("contracts", "Contracts"),
    ("agreement", "Contracts"),
    ("legal", "Contracts"),
    ("lease", "Contracts"),
    ("work", "Work"),
    ("business", "Work"),
    ("report", "Work"),
    ("reports", "Work"),
    ("presentation", "Work"),
    ("spreadsheet", "Work"),
    ("project", "Work"),
    ("notes", "Notes"),
    ("note", "Notes"),
    ("journal", "Notes"),
    ("idea", "Notes"),
    ("ideas", "Notes"),
    ("todo", "Notes"),
    ("meeting", "Notes"),
    ("career", "Career"),
    ("resume", "Career"),
    ("résumé", "Career"),
    ("cv", "Career"),
    ("job", "Career"),
    ("application", "Career"),
    ("education", "Education"),
    ("course", "Education"),
    ("lecture", "Education"),
    ("homework", "Education"),
    ("study", "Education"),
    ("certificate", "Education"),
    ("book", "Books"),
    ("books", "Books"),
    ("ebook", "Books"),
    ("novel", "Books"),
    ("literature", "Books"),
    ("manual", "Manuals"),
    ("manuals", "Manuals"),
    ("guide", "Manuals"),
    ("documentation", "Manuals"),
    ("instructions", "Manuals"),
    ("music", "Music"),
    ("song", "Music"),
    ("songs", "Music"),
    ("audio", "Music"),
    ("album", "Music"),
    ("podcast", "Podcasts"),
    ("podcasts", "Podcasts"),
    ("episode", "Podcasts"),
    ("spoken", "Podcasts"),
    ("audiobook", "Audiobooks"),
    ("audiobooks", "Audiobooks"),
    ("video", "Videos"),
    ("videos", "Videos"),
    ("movie", "Videos"),
    ("film", "Videos"),
    ("recording", "Videos"),
    ("clip", "Clips"),
    ("clips", "Clips"),
    ("photo", "Photos"),
    ("photos", "Photos"),
    ("image", "Photos"),
    ("images", "Photos"),
    ("picture", "Photos"),
    ("pictures", "Photos"),
    ("camera", "Photos"),
    ("document", "Other"),
    ("documents", "Other"),
    ("misc", "Other"),
    ("other", "Other"),
    ("uncategorized", "Other"),
];

pub fn normalize_category(raw: &str, custom: &[String], kind: FileKind) -> String {
    let cleaned = raw
        .trim()
        .trim_matches(|c: char| !c.is_alphanumeric() && c != ' ' && c != '-' && c != '&');
    if cleaned.is_empty() {
        return default_category(kind).to_string();
    }
    let lower = cleaned.to_lowercase();

    for extra in custom {
        let e = extra.trim();
        if !e.is_empty() && (e.eq_ignore_ascii_case(cleaned) || e.to_lowercase() == lower) {
            return e.to_string();
        }
    }
    if let Some((_, canonical)) = SYNONYMS.iter().find(|(syn, _)| *syn == lower) {
        return (*canonical).to_string();
    }
    // A model may answer with a multi-word phrase ("nature / landscape").
    for (syn, canonical) in SYNONYMS {
        if lower.contains(syn) && syn.len() >= 4 {
            return (*canonical).to_string();
        }
    }
    if BASE_CATEGORIES
        .iter()
        .any(|c| c.eq_ignore_ascii_case(cleaned))
    {
        return BASE_CATEGORIES
            .iter()
            .find(|c| c.eq_ignore_ascii_case(cleaned))
            .unwrap()
            .to_string();
    }
    default_category(kind).to_string()
}

pub fn default_category(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Image => "Photos",
        FileKind::Pdf | FileKind::Text | FileKind::Document => "Other",
        FileKind::Audio => "Music",
        FileKind::Video => "Videos",
        FileKind::Other => "Other",
    }
}

/// Categories that make sense for a file kind. Small models sometimes answer
/// "Contracts" for an MP3 or "Photos" for a PDF; those get repaired.
pub fn allowed_for_kind(kind: FileKind, category: &str) -> bool {
    match kind {
        FileKind::Image => matches!(
            category,
            "Photos"
                | "Nature"
                | "Travel"
                | "People"
                | "Screenshots"
                | "Receipts"
                | "Finance"
                | "Scans"
                | "Work"
                | "Other"
        ),
        FileKind::Pdf | FileKind::Text | FileKind::Document => matches!(
            category,
            "Finance"
                | "Contracts"
                | "Work"
                | "Notes"
                | "Career"
                | "Education"
                | "Books"
                | "Manuals"
                | "Scans"
                | "Receipts"
                | "Travel"
                | "Other"
        ),
        FileKind::Audio => matches!(category, "Music" | "Podcasts" | "Audiobooks" | "Other"),
        FileKind::Video => matches!(
            category,
            "Videos" | "Clips" | "Nature" | "Travel" | "People" | "Music" | "Work" | "Other"
        ),
        FileKind::Other => true,
    }
}

pub fn allowed_for_prompt(custom: &[String]) -> Vec<String> {
    let mut all: Vec<String> = BASE_CATEGORIES.iter().map(|c| c.to_string()).collect();
    for c in custom {
        let c = c.trim();
        if !c.is_empty() && !all.iter().any(|existing| existing.eq_ignore_ascii_case(c)) {
            all.push(c.to_string());
        }
    }
    all
}

/// Cheap category guess used by the offline heuristic.
pub fn guess_from_text(kind: FileKind, text: &str) -> &'static str {
    let lower = text.to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| lower.contains(n));

    if matches!(kind, FileKind::Image | FileKind::Video) {
        let words: Vec<&str> = lower
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        let has_word = |needle: &str| words.contains(&needle);

        if has(&[
            "screenshot",
            "screen capture",
            "user interface",
            "browser window",
        ]) {
            return "Screenshots";
        }
        if has(&["receipt"]) {
            return "Receipts";
        }
        if has(&["invoice", "financial document"]) {
            return "Finance";
        }
        if [
            "sunset",
            "sunrise",
            "mountain",
            "mountains",
            "lake",
            "lakes",
            "forest",
            "beach",
            "ocean",
            "landscape",
            "cloud",
            "clouds",
            "sky",
            "wildlife",
            "flower",
            "flowers",
            "tree",
            "trees",
            "nature",
            "river",
            "valley",
            "meadow",
            "snow",
            "desert",
            "island",
        ]
        .iter()
        .any(|word| has_word(word))
        {
            return "Nature";
        }
        if [
            "portrait", "person", "people", "selfie", "child", "children",
        ]
        .iter()
        .any(|word| has_word(word))
        {
            return "People";
        }
        if [
            "city",
            "street",
            "building",
            "buildings",
            "skyline",
            "architecture",
        ]
        .iter()
        .any(|word| has_word(word))
        {
            return "Travel";
        }
        return if kind == FileKind::Video {
            "Videos"
        } else {
            "Photos"
        };
    }

    if has(&[
        "contract",
        "agreement",
        "lease",
        "terms and conditions",
        "nda ",
    ]) {
        return "Contracts";
    }
    if has(&[
        "invoice",
        "receipt",
        "boleto",
        "fatura",
        "nota fiscal",
        "recibo",
        "statement",
        "tax return",
    ]) {
        return "Finance";
    }
    if has(&[
        "resume",
        "curriculum vitae",
        "work experience",
        "cover letter",
    ]) {
        return "Career";
    }
    if has(&[
        "lecture",
        "course",
        "homework",
        "assignment",
        "syllabus",
        "exam",
    ]) {
        return "Education";
    }
    if has(&["screenshot", "screen shot"]) {
        return "Screenshots";
    }
    if has(&["scanned by", "scan date", "scanner"]) {
        return "Scans";
    }
    if has(&["podcast", "episode ", "hosted by"]) {
        return "Podcasts";
    }
    if has(&["audiobook", "chapter 1", "narrated by"]) {
        return "Audiobooks";
    }
    if has(&["manual", "user guide", "instructions", "documentation"]) {
        return "Manuals";
    }
    if has(&[
        "meeting",
        "agenda",
        "minutes",
        "todo",
        "to-do",
        "journal",
        "idea",
        "ideas",
        "brainstorm",
    ]) {
        return "Notes";
    }
    if has(&[
        "report",
        "proposal",
        "quarterly",
        "roadmap",
        "budget",
        "presentation",
    ]) {
        return "Work";
    }
    match kind {
        FileKind::Image => "Photos",
        FileKind::Pdf | FileKind::Text | FileKind::Document => "Other",
        FileKind::Audio => "Music",
        FileKind::Video => "Videos",
        FileKind::Other => "Other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_synonyms_and_case() {
        assert_eq!(
            normalize_category("landscape", &[], FileKind::Image),
            "Nature"
        );
        assert_eq!(
            normalize_category("  TRAVEL ", &[], FileKind::Image),
            "Travel"
        );
        assert_eq!(normalize_category("finance", &[], FileKind::Pdf), "Finance");
        assert_eq!(
            normalize_category("weird made up", &[], FileKind::Pdf),
            "Other"
        );
    }

    #[test]
    fn keeps_custom_categories() {
        let custom = vec!["Screenshots".to_string(), "Board Papers".to_string()];
        assert_eq!(
            normalize_category("board papers", &custom, FileKind::Pdf),
            "Board Papers"
        );
        assert_eq!(
            normalize_category("Screenshots", &custom, FileKind::Image),
            "Screenshots"
        );
    }

    #[test]
    fn rejects_categories_that_cannot_fit_the_kind() {
        assert!(!allowed_for_kind(FileKind::Audio, "Contracts"));
        assert!(!allowed_for_kind(FileKind::Pdf, "Photos"));
        assert!(allowed_for_kind(FileKind::Pdf, "Finance"));
        assert!(allowed_for_kind(FileKind::Image, "Nature"));
    }

    #[test]
    fn agreements_win_over_incidental_invoice_mentions() {
        let text = "DESIGN SERVICES AGREEMENT. The Client will pay invoices within 30 days.";
        assert_eq!(guess_from_text(FileKind::Pdf, text), "Contracts");
    }

    #[test]
    fn reads_visual_descriptions() {
        assert_eq!(
            guess_from_text(
                FileKind::Image,
                "A mountain silhouette at sunset beside a lake"
            ),
            "Nature"
        );
        assert_eq!(
            guess_from_text(
                FileKind::Image,
                "A screenshot of a browser window with cards"
            ),
            "Screenshots"
        );
        assert_eq!(
            guess_from_text(
                FileKind::Video,
                "A city street at night with tall buildings"
            ),
            "Travel"
        );
    }

    #[test]
    fn every_base_category_round_trips() {
        for c in BASE_CATEGORIES {
            assert_eq!(normalize_category(c, &[], FileKind::Image), *c);
        }
    }
}
