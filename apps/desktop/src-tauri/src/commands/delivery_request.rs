//! The kinds of delivery a person asked for in their own words.
//!
//! The permission check lets a push, merge, release, deploy or publish through
//! without a question only when the person's message asked for that kind. The
//! text read here is what the person typed, never a prompt Jackalope or an
//! agent composed. Only a direct request counts ("push it", "then deploy",
//! "can you merge the PR"); a mention ("the deploy script"), a question about
//! one, a refusal ("don't push") or a request that waits on the person
//! ("merge after I approve") grants nothing, and a kind refused anywhere in
//! the text is never granted. The reading errs toward asking.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Delivery {
    Push,
    Merge,
    Release,
    Deploy,
    Publish,
}

impl Delivery {
    /// The verb for activity lines, as in "you asked to deploy".
    pub fn verb(self) -> &'static str {
        match self {
            Self::Push => "push",
            Self::Merge => "merge",
            Self::Release => "release",
            Self::Deploy => "deploy",
            Self::Publish => "publish",
        }
    }
}

/// Text beyond this is pasted material, not a request.
const READ_LIMIT: usize = 20_000;
const LINE_LIMIT: usize = 400;

const NEGATIONS: [&str; 21] = [
    "not",
    "don't",
    "dont",
    "never",
    "without",
    "no",
    "avoid",
    "skip",
    "except",
    "cannot",
    "can't",
    "cant",
    "won't",
    "wont",
    "shouldn't",
    "shouldnt",
    "wouldn't",
    "instead",
    "rather",
    "nor",
    "stop",
];
/// Words that make a clause a question or a report rather than a request.
const ASIDES: [&str; 12] = [
    "why", "how", "what", "whether", "did", "does", "didn't", "doesn't", "should", "which", "who",
    "where",
];
const CONDITIONS: [&str; 8] = [
    "if", "when", "whenever", "once", "after", "before", "until", "unless",
];
const PERSON: [&str; 12] = [
    "i", "i've", "i'm", "i'll", "i'd", "me", "my", "we", "we've", "we'll", "we're", "our",
];
/// Words after a request that hand the step back to the person.
const DEFERRALS: [&str; 10] = [
    "ask",
    "asking",
    "approval",
    "permission",
    "confirmation",
    "yet",
    "later",
    "myself",
    "ourselves",
    "manually",
];
const LEADS: [&str; 19] = [
    ",",
    "please",
    "then",
    "and",
    "or",
    "also",
    "now",
    "just",
    "finally",
    "next",
    "afterwards",
    "ok",
    "okay",
    "yes",
    "yep",
    "sure",
    "let's",
    "lets",
    "kindly",
];
const CHAIN: [&str; 6] = [",", "and", "or", "then", "also", "commit"];
/// Words before `to` that make what follows a request ("I need you to push").
const WANTS: [&str; 9] = [
    "want", "need", "like", "free", "sure", "remember", "you", "ahead", "please",
];
const ASKS: [&str; 4] = ["can", "could", "would", "will"];
/// Clause openings that state something instead of asking for it.
const SUBJECTS: [&str; 22] = [
    "i", "we", "the", "a", "an", "this", "that", "these", "those", "it", "there", "my", "our",
    "your", "his", "her", "their", "he", "she", "they", "looks", "seems",
];
/// Words after a delivery word that make it a thing being discussed.
const NOUN_FOLLOWERS: [&str; 122] = [
    "notification",
    "notifications",
    "script",
    "scripts",
    "notes",
    "note",
    "conflict",
    "conflicts",
    "workflow",
    "workflows",
    "pipeline",
    "pipelines",
    "button",
    "buttons",
    "config",
    "configuration",
    "command",
    "commands",
    "step",
    "steps",
    "job",
    "jobs",
    "process",
    "key",
    "keys",
    "hook",
    "hooks",
    "log",
    "logs",
    "doc",
    "docs",
    "documentation",
    "guide",
    "target",
    "targets",
    "candidate",
    "date",
    "plan",
    "checklist",
    "tool",
    "tools",
    "queue",
    "request",
    "requests",
    "failure",
    "failures",
    "error",
    "errors",
    "issue",
    "issues",
    "problem",
    "problems",
    "bug",
    "bugs",
    "flow",
    "logic",
    "code",
    "function",
    "handler",
    "setting",
    "settings",
    "permission",
    "permissions",
    "check",
    "checks",
    "status",
    "history",
    "time",
    "times",
    "token",
    "tokens",
    "url",
    "page",
    "preview",
    "previews",
    "gate",
    "gates",
    "rule",
    "rules",
    "policy",
    "protection",
    "access",
    "rights",
    "dialog",
    "screen",
    "view",
    "tab",
    "feature",
    "features",
    "support",
    "behaviour",
    "behavior",
    "test",
    "tests",
    "fail",
    "fails",
    "failed",
    "failing",
    "broke",
    "broken",
    "breaks",
    "is",
    "are",
    "was",
    "were",
    "has",
    "have",
    "had",
    "isn't",
    "does",
    "did",
    "will",
    "should",
    "would",
    "works",
    "worked",
    "succeeded",
    "happens",
    "happened",
    "runs",
    "ran",
    "started",
];
/// What a named thing is when it is built rather than delivered ("a release build").
const BUILT: [&str; 8] = [
    "build",
    "builds",
    "mode",
    "binary",
    "profile",
    "bundle",
    "artifact",
    "artifacts",
];
const RUNS: [&str; 6] = ["run", "trigger", "start", "kick", "do", "rerun"];
const CREATES: [&str; 6] = ["cut", "create", "make", "tag", "draft", "prepare"];
const RUNNABLE: [&str; 10] = [
    "script",
    "scripts",
    "workflow",
    "workflows",
    "pipeline",
    "pipelines",
    "job",
    "jobs",
    "command",
    "step",
];
const FILLERS: [&str; 19] = [
    "a",
    "an",
    "the",
    "new",
    "another",
    "beta",
    "stable",
    "patch",
    "minor",
    "major",
    "production",
    "prod",
    "staging",
    "off",
    "this",
    "that",
    "next",
    "final",
    "github",
];
const SHARED_BRANCHES: [&str; 8] = [
    "main",
    "master",
    "trunk",
    "production",
    "prod",
    "staging",
    "develop",
    "default",
];

fn verb(token: &str) -> Option<Delivery> {
    Some(match token {
        "push" => Delivery::Push,
        "merge" => Delivery::Merge,
        "release" => Delivery::Release,
        "deploy" | "redeploy" => Delivery::Deploy,
        "publish" => Delivery::Publish,
        _ => return None,
    })
}

fn noun(token: &str) -> Option<Delivery> {
    match token {
        "deployment" => Some(Delivery::Deploy),
        _ => verb(token),
    }
}

/// The kinds of delivery `text`, a message the person typed, asks for.
pub fn requested(text: &str) -> Vec<Delivery> {
    requested_in([text])
}

/// The kinds the person's messages ask for together. A kind one message
/// refuses is not granted by another.
pub fn requested_in<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<Delivery> {
    let mut granted = Vec::new();
    let mut refused = Vec::new();
    for text in texts {
        for (tokens, question) in clauses(&prose(text)) {
            read_clause(&tokens, question, &mut granted, &mut refused);
        }
    }
    granted.retain(|kind| !refused.contains(kind));
    granted.sort();
    granted.dedup();
    granted
}

/// The text without code, quotations and pasted output, in lower case.
fn prose(text: &str) -> String {
    let mut out = String::new();
    let mut fenced = false;
    let mut read = 0;
    for line in text.lines() {
        read += line.len() + 1;
        if read > READ_LIMIT {
            break;
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced || trimmed.starts_with('>') || line.len() > LINE_LIMIT {
            continue;
        }
        // Inline code names a thing; it is not the request itself.
        for (index, piece) in line.split('`').enumerate() {
            if index % 2 == 0 {
                out.push_str(piece);
            } else {
                out.push(' ');
            }
        }
        out.push('\n');
    }
    let mut out = out.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'");
    for reminder in ["don't forget to", "do not forget to", "dont forget to"] {
        out = out.replace(reminder, "remember to");
    }
    out
}

/// Each clause as its words, with `,` kept as a word, and whether it is a question.
fn clauses(text: &str) -> Vec<(Vec<String>, bool)> {
    let mut found = Vec::new();
    let mut tokens: Vec<String> = Vec::new();
    let mut word = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut end = |tokens: &mut Vec<String>, question: bool| {
        if !tokens.is_empty() {
            found.push((std::mem::take(tokens), question));
        }
    };
    for (index, &c) in chars.iter().enumerate() {
        let joins = c.is_alphanumeric() || matches!(c, '\'' | '-' | '_');
        if joins {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            let finished = std::mem::take(&mut word);
            let finished = finished.trim_matches(['\'', '-', '_']);
            if !finished.is_empty() {
                tokens.push(finished.to_string());
            }
        }
        let boundary = chars.get(index + 1).is_none_or(|next| next.is_whitespace());
        match c {
            ',' | '/' | '&' | '+' => tokens.push(",".into()),
            '?' => end(&mut tokens, true),
            '\n' | '!' | ';' | '(' | ')' => end(&mut tokens, false),
            '.' | ':' if boundary => end(&mut tokens, false),
            _ => {}
        }
    }
    if !word.is_empty() {
        tokens.push(word.trim_matches(['\'', '-', '_']).to_string());
    }
    end(&mut tokens, false);
    found
}

fn has(list: &[&str], token: &str) -> bool {
    list.contains(&token)
}

fn read_clause(
    tokens: &[String],
    question: bool,
    granted: &mut Vec<Delivery>,
    refused: &mut Vec<Delivery>,
) {
    let token = |index: usize| tokens.get(index).map_or("", String::as_str);
    let polite = tokens.iter().any(|word| word == "please")
        || tokens
            .windows(2)
            .any(|pair| has(&ASKS, &pair[0]) && pair[1] == "you");
    let mut negated = false;
    let mut aside = question && !polite;
    // Inside a condition ("when you push"), until its comma.
    let mut open = false;
    let mut conditioned = false;
    // A condition that waits on the person ("once I've looked, ...").
    let mut gated = false;
    let mut segment = 0;
    for index in 0..tokens.len() {
        let word = token(index);
        if word == "," {
            // A list of steps stays inside its condition ("unless asked to commit, push").
            let listed =
                index > 0 && (token(index - 1) == "commit" || verb(token(index - 1)).is_some());
            open &= listed;
            segment = index + 1;
            continue;
        }
        if word == "but" {
            negated = false;
        } else if has(&NEGATIONS, word) {
            negated = true;
        } else if has(&ASIDES, word) {
            aside = true;
        } else if has(&CONDITIONS, word) {
            open = true;
            conditioned = true;
        } else if conditioned && has(&PERSON, word) {
            gated = true;
        }
        let Some((kind, last)) = delivery_at(tokens, index) else {
            continue;
        };
        if negated {
            refused.push(kind);
            continue;
        }
        if aside
            || open
            || gated
            || !imperative(tokens, index, segment)
            || states(&tokens[last + 1..])
            || defers(&tokens[last + 1..])
            || kind == Delivery::Merge && merges_inward(&tokens[last + 1..])
        {
            continue;
        }
        granted.push(kind);
        if kind == Delivery::Push {
            let rest = &tokens[last + 1..];
            // Pushing to a shared branch lands the work there.
            if rest
                .windows(4)
                .chain(rest.windows(3))
                .chain(rest.windows(2))
                .any(|window| {
                    matches!(window[0].as_str(), "to" | "into" | "onto")
                        && has(&SHARED_BRANCHES, window.last().map_or("", String::as_str))
                })
            {
                granted.push(Delivery::Merge);
            }
            if tokens.iter().any(|word| word == "tag" || word == "tags") {
                granted.push(Delivery::Release);
            }
        }
    }
}

/// The delivery the word at `index` asks for and where its phrase ends: a verb
/// ("deploy it") or a verb with the thing it runs or makes ("cut a release").
fn delivery_at(tokens: &[String], index: usize) -> Option<(Delivery, usize)> {
    let word = tokens[index].as_str();
    let after = |from: usize| {
        let mut next = from + 1;
        while tokens
            .get(next)
            .is_some_and(|word| has(&CHAIN, word) || verb(word).is_some())
        {
            next += 1;
        }
        tokens.get(next).map_or("", String::as_str)
    };
    if let Some(kind) = verb(word) {
        return (!has(&NOUN_FOLLOWERS, after(index)) && !has(&BUILT, after(index)))
            .then_some((kind, index));
    }
    let runs = has(&RUNS, word);
    if !runs && !has(&CREATES, word) {
        return None;
    }
    let mut at = index + 1;
    while at < index + 4 && tokens.get(at).is_some_and(|word| has(&FILLERS, word)) {
        at += 1;
    }
    let kind = noun(tokens.get(at)?)?;
    if !runs && kind != Delivery::Release {
        return None;
    }
    let follower = tokens.get(at + 1).map_or("", String::as_str);
    let discussed = has(&BUILT, follower)
        || has(&NOUN_FOLLOWERS, follower) && !(runs && has(&RUNNABLE, follower));
    (!discussed).then_some((kind, at))
}

/// Whether the word at `index` stands where a request puts its verb.
fn imperative(tokens: &[String], index: usize, segment: usize) -> bool {
    let token = |index: usize| tokens.get(index).map_or("", String::as_str);
    // "squash merge it" asks for the merge.
    let mut index = index;
    while index > segment && matches!(token(index - 1), "squash" | "auto") {
        index -= 1;
    }
    if index == segment {
        return true;
    }
    let before = token(index - 1);
    let earlier = if index >= 2 { token(index - 2) } else { "" };
    let asked = |range: &[String]| {
        range
            .iter()
            .any(|word| word == "please" || word == "let's" || word == "lets")
            || range
                .windows(2)
                .any(|pair| has(&ASKS, &pair[0]) && pair[1] == "you")
            || range
                .windows(2)
                .any(|pair| has(&WANTS, &pair[0]) && pair[1] == "to")
    };
    match before {
        "to" => has(&WANTS, earlier),
        "you" => has(&ASKS, earlier),
        "can" | "may" => earlier == "you",
        "and" | "or" | "then" | "also" | "but" => {
            let opening = &tokens[segment..index];
            let first = opening
                .iter()
                .find(|word| !has(&LEADS, word))
                .map_or("", String::as_str);
            !has(&SUBJECTS, first) || asked(opening)
        }
        lead => has(&LEADS, lead),
    }
}

/// Whether the words up to the next comma report on a delivery ("deploy to prod
/// broke") instead of asking for one.
fn states(rest: &[String]) -> bool {
    const REPORTS: [&str; 17] = [
        "is", "are", "was", "were", "isn't", "wasn't", "aren't", "has", "had", "broke", "broken",
        "failed", "fails", "failing", "crashed", "works", "worked",
    ];
    rest.iter()
        .take_while(|word| word.as_str() != ",")
        .any(|word| has(&REPORTS, word))
}

/// Whether a merge brings a shared branch into the work ("merge main into your
/// branch"), which is local, instead of landing the work on one.
fn merges_inward(rest: &[String]) -> bool {
    let rest: Vec<&str> = rest
        .iter()
        .map(String::as_str)
        .take_while(|word| *word != ",")
        .collect();
    let shared_within = |from: usize| {
        rest.iter()
            .skip(from)
            .take(3)
            .any(|word| has(&SHARED_BRANCHES, word))
    };
    let lands = (0..rest.len())
        .any(|at| matches!(rest[at], "to" | "into" | "onto") && shared_within(at + 1));
    !lands
        && (rest.contains(&"into")
            || shared_within(0)
            || rest
                .iter()
                .take(3)
                .any(|word| matches!(*word, "origin" | "upstream" | "target" | "base")))
}

/// Whether what follows a request hands the step back to the person.
fn defers(rest: &[String]) -> bool {
    let mut waits = false;
    let mut skip = 0;
    for word in rest {
        let word = word.as_str();
        if skip > 0 {
            skip -= 1;
            continue;
        }
        // "without asking" is the opposite of deferring.
        if matches!(word, "without" | "no" | "not" | "don't" | "dont" | "never") {
            skip = 2;
            continue;
        }
        if has(&DEFERRALS, word) || waits && has(&PERSON, word) {
            return true;
        }
        waits |= has(&CONDITIONS, word);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::Delivery::{Deploy, Merge, Publish, Push, Release};
    use super::*;

    #[track_caller]
    fn asks_for(text: &str, kinds: &[Delivery]) {
        assert_eq!(requested(text), kinds, "{text}");
    }

    #[test]
    fn direct_requests_grant_their_kind() {
        asks_for("Commit, push and deploy this.", &[Push, Deploy]);
        asks_for("push it", &[Push]);
        asks_for("Fix the parser. Then commit and push.", &[Push]);
        asks_for("can you merge the PR?", &[Merge]);
        asks_for("Please open a PR and merge it", &[Merge]);
        asks_for("I want you to deploy this to staging", &[Deploy]);
        asks_for("we need to publish the package", &[Publish]);
        asks_for("Looks good, merge it", &[Merge]);
        asks_for("ok deploy", &[Deploy]);
        asks_for("Don't forget to push when you're done", &[Push]);
        asks_for("When you're done, commit and push", &[Push]);
        asks_for("cut a beta release", &[Release]);
        asks_for("Run the deploy script", &[Deploy]);
        asks_for("release v0.2.0", &[Release]);
        asks_for("push/deploy", &[Push, Deploy]);
        asks_for("deploy without asking", &[Deploy]);
        asks_for("Merge it but don't deploy", &[Merge]);
        asks_for("don't deploy, but push", &[Push]);
        asks_for("open a PR and squash merge it", &[Merge]);
        asks_for("you can merge it", &[Merge]);
        asks_for("merge this into main", &[Merge]);
        asks_for("merge to master and deploy", &[Merge, Deploy]);
    }

    #[test]
    fn pushing_to_a_shared_branch_or_a_tag_grants_what_it_does() {
        asks_for("push it to master", &[Push, Merge]);
        asks_for("commit and push to origin main", &[Push, Merge]);
        asks_for("push to my branch", &[Push]);
        asks_for("tag v1.2.0 and push the tag", &[Push, Release]);
    }

    #[test]
    fn mentions_questions_and_reports_grant_nothing() {
        for text in [
            "why did the push fail?",
            "write a deploy script",
            "the deploy is broken",
            "Fix the push notification settings",
            "update the release notes",
            "resolve the merge conflicts",
            "should we merge this?",
            "how do I deploy this",
            "I pushed it already",
            "the build and deploy are slow",
            "I looked at the push, merge and deploy logs",
            "After the merge, deploy broke",
            "make a release build",
            "figure out how to publish",
            "I'll push it myself",
            "ship it",
            "this is ready to merge",
            "Release 2.0 is out",
            "Deploy to prod broke yesterday",
            "pushing is slow",
            "add a force-push guard",
        ] {
            asks_for(text, &[]);
        }
    }

    #[test]
    fn refusals_and_requests_that_wait_on_the_person_grant_nothing() {
        for text in [
            "don't push",
            "Do not deploy.",
            "commit without pushing or merging",
            "never deploy without asking",
            "only merge after I approve",
            "merge main into your branch",
            "merge the latest master in",
            "Fetch the target, merge it into the task branch and resolve each conflict, then run the checks. Commit the merge locally, and do not push or change the pull request until I approve that concrete action.",
            "deploy once I've looked at it",
            "after I approve, merge it",
            "push but ask me first",
            "ask before you deploy",
            "before you push, run the tests",
            "Leave it unless the instructions ask you to commit, push, merge or deploy; then do it",
            "don't push, merge or deploy",
            "merge it later",
            "don't deploy yet",
        ] {
            asks_for(text, &[]);
        }
        // A refusal anywhere wins over a request elsewhere.
        asks_for("Push it. Actually don't push.", &[]);
        assert_eq!(requested_in(["deploy it", "do not deploy"]), []);
        assert_eq!(requested_in(["commit this", "and push it"]), [Push]);
    }

    #[test]
    fn code_quotations_and_pasted_output_are_not_requests() {
        asks_for("Explain this:\n```\npush it\ndeploy\n```", &[]);
        asks_for("> please deploy\nwhat does this mean", &[]);
        asks_for("what does `deploy it` do here", &[]);
        asks_for(&format!("{}\ndeploy it", "x".repeat(READ_LIMIT)), &[]);
        asks_for(&format!("log: {} deploy it", "y ".repeat(LINE_LIMIT)), &[]);
    }
}
