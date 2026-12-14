//! The invented world every scene draws: a team, a repository's files, its merge requests. People and places are
//! made up (no real person, host or project). Times are seconds before `NOW`, the clock the app is pinned to
//! (`ARTOO_SNAPSHOT_NOW`), so "3 h ago" reads the same on any day and the commits keep their hashes.

/// 2026-11-20 09:30 UTC: the gallery's now.
pub const NOW: i64 = 1_795_167_000;
pub const MIN: i64 = 60;
pub const HOUR: i64 = 60 * MIN;
pub const DAY: i64 = 24 * HOUR;

/// Files a commit or a push writes, whole: each path and its text.
pub type Files = Vec<(String, String)>;

/// A commit on main: who, its message, what it writes, how long ago.
pub type Commit = (Person, String, Files, i64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Person {
    pub login: &'static str,
    pub name: &'static str,
}

pub const YOU: Person = Person {
    login: "you",
    name: "Rowan Vale",
};
pub const EMBER: Person = Person {
    login: "ember",
    name: "Ember Lind",
};
pub const JUNIPER: Person = Person {
    login: "juniper",
    name: "Juniper Hale",
};
pub const KESTREL: Person = Person {
    login: "kestrel",
    name: "Kestrel Okafor",
};
pub const WREN: Person = Person {
    login: "wren",
    name: "Wren Adeyemi",
};
pub const SOREN: Person = Person {
    login: "soren",
    name: "Soren Quill",
};
pub const MARLOWE: Person = Person {
    login: "marlowe",
    name: "Marlowe Castellanos-Whitfield",
};

pub const TEAM: [Person; 6] = [EMBER, JUNIPER, KESTREL, WREN, SOREN, MARLOWE];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Opened,
    Merged,
    Closed,
}

/// A note of a discussion: who, what, how long ago.
#[derive(Clone, Debug)]
pub struct Note {
    pub who: Person,
    pub body: String,
    pub ago: i64,
}

#[derive(Clone, Debug)]
pub struct Discussion {
    pub notes: Vec<Note>,
    /// On a line of a file (its path, its line in the version written on), else general.
    pub at: Option<(String, u32)>,
    /// The version it was written on, counted from 1; the latest when none. An older one makes it outdated when
    /// the line changed since.
    pub version: Option<usize>,
    pub resolved: Option<Person>,
}

/// One push of a request's branch: the files it writes on the base, whole.
#[derive(Clone, Debug)]
pub struct Version {
    pub files: Vec<(String, String)>,
    pub ago: i64,
}

#[derive(Clone, Debug)]
pub struct Request {
    pub iid: u64,
    pub title: String,
    pub author: Person,
    pub reviewers: Vec<Person>,
    pub branch: String,
    pub target: String,
    pub draft: bool,
    pub conflicts: bool,
    pub state: State,
    pub created: i64,
    pub description: String,
    pub labels: Vec<&'static str>,
    pub milestone: Option<(&'static str, &'static str)>,
    pub approved_by: Vec<Person>,
    pub approvals_required: u32,
    /// The latest pipeline's status (`success`, `failed`, `running`), with its failed job's name.
    pub pipeline: Option<(&'static str, Option<&'static str>)>,
    pub versions: Vec<Version>,
    pub discussions: Vec<Discussion>,
}

impl Request {
    pub fn updated(&self) -> i64 {
        let last_note = (self.discussions.iter())
            .flat_map(|d| d.notes.iter().map(|n| n.ago))
            .min();
        let pushed = self.versions.last().map_or(self.created, |v| v.ago);
        last_note.map_or(pushed, |n| n.min(pushed))
    }
}

/// A to-do of the Inbox: who asked what of you, on which request.
#[derive(Clone, Debug)]
pub struct Todo {
    pub id: u64,
    pub action: &'static str,
    pub who: Person,
    pub iid: u64,
    pub ago: i64,
    /// The note it is about: its discussion's place in the request's, then the note's in the discussion.
    pub note: Option<(usize, usize)>,
}

/// What a scene draws: the repository's files and history, its requests, the to-dos.
#[derive(Clone, Debug)]
pub struct World {
    /// Names the repository built from it, so worlds that differ never share one.
    pub name: String,
    pub files: Vec<(String, String)>,
    /// Commits on main after the first, oldest first: who, what, the files they write, how long ago.
    pub history: Vec<Commit>,
    pub requests: Vec<Request>,
    pub todos: Vec<Todo>,
    /// Uncommitted changes left in the working tree.
    pub dirty: Vec<(String, String)>,
    /// Ignored folders on disk (`build/`, `.idea/`), for Code's faded rows.
    pub ignored: Vec<(String, String)>,
    /// Main and each request's branch fetched from origin, as remote-tracking refs (Branches' Remote tab).
    pub fetched: bool,
}

const LOGIN_VM: &str = "package com.acme.payments.login

import com.acme.payments.core.Result

class LoginViewModel(private val auth: AuthRepository) {
    var state: LoginState = LoginState.Idle
        private set

    fun signIn(email: String, password: String) {
        state = LoginState.Loading
        state = when (val result = auth.signIn(email, password)) {
            is Result.Ok -> LoginState.SignedIn(result.value)
            is Result.Err -> LoginState.Failed(result.error.message ?: \"Sign-in failed\")
        }
    }
}
";

const RETRY: &str = "package com.acme.payments.network

import kotlinx.coroutines.delay

suspend fun <T> retrying(times: Int = 3, block: suspend () -> T): T {
    repeat(times - 1) {
        runCatching { return block() }
        delay(500)
    }
    return block()
}
";

const MONEY: &str = "package com.acme.payments.core

import java.math.BigDecimal
import java.math.RoundingMode

data class Money(val amount: BigDecimal, val currency: String) {
    fun rounded(): Money = copy(amount = amount.setScale(2, RoundingMode.HALF_EVEN))

    override fun toString(): String = \"$amount $currency\"
}
";

fn base_files() -> Vec<(String, String)> {
    let f = |p: &str, t: &str| (p.to_owned(), t.to_owned());
    vec![
        f(
            "README.md",
            "# payments-service\n\nThe payments app's service layer: sign-in, transfers, retries.\n\n## Build\n\n    ./gradlew build\n",
        ),
        f(".gitignore", "build/\n.idea/\n*.log\n"),
        f(
            "settings.gradle.kts",
            "rootProject.name = \"payments-service\"\ninclude(\":app\")\n",
        ),
        f(
            "app/build.gradle.kts",
            "plugins {\n    kotlin(\"jvm\") version \"2.1.0\"\n}\n\ndependencies {\n    implementation(\"org.jetbrains.kotlinx:kotlinx-coroutines-core:1.9.0\")\n}\n",
        ),
        f(
            "app/src/main/kotlin/com/acme/payments/login/LoginViewModel.kt",
            LOGIN_VM,
        ),
        f(
            "app/src/main/kotlin/com/acme/payments/login/LoginState.kt",
            "package com.acme.payments.login\n\nsealed interface LoginState {\n    data object Idle : LoginState\n    data object Loading : LoginState\n    data class SignedIn(val user: String) : LoginState\n    data class Failed(val message: String) : LoginState\n}\n",
        ),
        f(
            "app/src/main/kotlin/com/acme/payments/network/Retry.kt",
            RETRY,
        ),
        f("app/src/main/kotlin/com/acme/payments/core/Money.kt", MONEY),
        f(
            "app/src/main/kotlin/com/acme/payments/core/Result.kt",
            "package com.acme.payments.core\n\nsealed interface Result<out T> {\n    data class Ok<T>(val value: T) : Result<T>\n    data class Err(val error: Throwable) : Result<Nothing>\n}\n",
        ),
        f(
            "app/src/test/kotlin/com/acme/payments/core/MoneyTest.kt",
            "package com.acme.payments.core\n\nimport kotlin.test.Test\nimport kotlin.test.assertEquals\n\nclass MoneyTest {\n    @Test\n    fun roundsHalfEven() {\n        assertEquals(\"2.12 EUR\", Money(\"2.125\".toBigDecimal(), \"EUR\").rounded().toString())\n    }\n}\n",
        ),
        f(
            "docs/architecture.md",
            "# Architecture\n\nScreens hold a view model; view models call repositories; repositories call the network.\n",
        ),
    ]
}

fn history() -> Vec<Commit> {
    let f = |p: &str, t: &str| (p.to_owned(), t.to_owned());
    vec![
        (
            JUNIPER,
            "Add the login screen's state".into(),
            vec![f(
                "docs/login.md",
                "# Login\n\nIdle → Loading → SignedIn or Failed.\n",
            )],
            12 * DAY,
        ),
        (
            KESTREL,
            "Retry transient network failures".into(),
            vec![
                f(
                    "docs/network.md",
                    "# Network\n\nRetries: three, half a second apart.\n",
                ),
                // A commit of code, for a diff of a language (Branches' comments).
                f(
                    "app/src/main/kotlin/com/acme/payments/network/Retry.kt",
                    &RETRY
                        .replace("repeat(times - 1) {", "repeat(times - 1) { attempt ->")
                        .replace(
                            "        delay(500)",
                            "        log(\"retry ${attempt + 1} of $times\")\n        delay(500)",
                        ),
                ),
            ],
            9 * DAY,
        ),
        (
            EMBER,
            "Round money half-even".into(),
            vec![f(
                "docs/money.md",
                "# Money\n\nAmounts round half-even to two places.\n",
            )],
            5 * DAY,
        ),
        (
            WREN,
            "Document the build".into(),
            vec![f(
                "docs/build.md",
                "# Build\n\n`./gradlew build` runs the tests and the lint.\n",
            )],
            2 * DAY + 3 * HOUR,
        ),
        (
            YOU,
            "Tidy the README".into(),
            vec![f(
                "README.md",
                "# payments-service\n\nThe payments app's service layer: sign-in, transfers, retries.\n\n## Build\n\n    ./gradlew build\n\n## Docs\n\nSee `docs/`.\n",
            )],
            5 * HOUR,
        ),
    ]
}

fn note(who: Person, body: &str, ago: i64) -> Note {
    Note {
        who,
        body: body.to_owned(),
        ago,
    }
}

fn login_request() -> Request {
    let vm = "app/src/main/kotlin/com/acme/payments/login/LoginViewModel.kt";
    let v1 = LOGIN_VM.replace("\"Sign-in failed\"", "LoginStrings.ERROR");
    let v2 = v1.replace(
        "    fun signIn(email: String, password: String) {",
        "    fun signIn(email: String, password: String) {\n        if (email.isBlank()) return",
    );
    let v3 = v2.replace(
        "if (email.isBlank()) return",
        "if (email.isBlank() || password.isBlank()) return",
    );
    let strings = (
        "app/src/main/kotlin/com/acme/payments/login/LoginStrings.kt".to_owned(),
        "package com.acme.payments.login\n\nobject LoginStrings {\n    const val ERROR = \"Sign-in failed\"\n    const val RETRY = \"Try again\"\n}\n".to_owned(),
    );
    Request {
        iid: 398,
        title: "Refactor the login screen state".into(),
        author: JUNIPER,
        reviewers: vec![YOU, EMBER],
        branch: "feature/login-state".into(),
        target: "main".into(),
        draft: false,
        conflicts: false,
        state: State::Opened,
        created: 3 * DAY,
        description: "Moves the login screen's strings out of the view model and guards an empty form.\n\n- [x] Strings in `LoginStrings`\n- [ ] Empty password guarded\n".into(),
        labels: vec!["android", "refactor"],
        milestone: Some(("Sprint 48", "2026-11-28")),
        approved_by: vec![EMBER],
        approvals_required: 2,
        pipeline: Some(("failed", Some("lint"))),
        versions: vec![
            Version {
                files: vec![(vm.into(), v1), strings.clone()],
                ago: 2 * DAY,
            },
            Version {
                files: vec![(vm.into(), v2), strings.clone()],
                ago: 20 * HOUR,
            },
            Version {
                files: vec![(vm.into(), v3), strings],
                ago: 3 * HOUR,
            },
        ],
        discussions: vec![
            Discussion {
                notes: vec![
                    note(
                        EMBER,
                        "If `message` is null we show the literal — should that come from `LoginStrings.ERROR`?",
                        2 * DAY - HOUR,
                    ),
                    note(JUNIPER, "Yes, @ember, moved it. Same for the retry label.", 2 * DAY - 2 * HOUR),
                ],
                at: Some((vm.into(), 12)),
                version: Some(1),
                resolved: None,
            },
            Discussion {
                notes: vec![note(
                    EMBER,
                    "An empty email returns quietly — should the form say why?",
                    19 * HOUR,
                )],
                at: Some((vm.into(), 10)),
                version: Some(2),
                resolved: None,
            },
            Discussion {
                notes: vec![
                    note(
                        YOU,
                        "Could the password be guarded the same way?",
                        4 * HOUR,
                    ),
                    note(JUNIPER, "Done in the last push.", 3 * HOUR),
                ],
                at: None,
                version: None,
                resolved: Some(YOU),
            },
            // A long one, its middle folded when read whole (Design round 88, A3).
            Discussion {
                notes: vec![
                    note(
                        KESTREL,
                        "Lint fails on the unused import in `LoginState.kt` — unrelated, but blocks the pipeline.",
                        2 * HOUR,
                    ),
                    note(JUNIPER, "Which import? `LoginState.kt` builds clean here.", 110 * MIN),
                    note(
                        KESTREL,
                        "`kotlinx.coroutines.flow.map`: CI runs ktlint with the strict rules.",
                        100 * MIN,
                    ),
                    note(JUNIPER, "Ah, the strict set. I only had the default one.", 90 * MIN),
                    note(
                        YOU,
                        "The strict set is in `.editorconfig` since last week; worth a line in the README.",
                        HOUR,
                    ),
                    note(JUNIPER, "Added it to the README in this branch.", 50 * MIN),
                    note(KESTREL, "Thanks. If it passes I am happy to approve.", 40 * MIN),
                    note(JUNIPER, "Pushed the fix; lint is green now.", 12 * MIN),
                ],
                at: None,
                version: None,
                resolved: None,
            },
        ],
    }
}

fn retry_request() -> Request {
    let path = "app/src/main/kotlin/com/acme/payments/network/Retry.kt";
    let backoff = RETRY.replace(
        "        delay(500)",
        "        delay(500L shl it) // 0.5 s, 1 s, 2 s",
    );
    Request {
        iid: 412,
        title: "Payment retry with exponential backoff".into(),
        author: KESTREL,
        reviewers: vec![YOU],
        branch: "feature/retry-backoff".into(),
        target: "main".into(),
        draft: false,
        conflicts: false,
        state: State::Opened,
        created: 26 * HOUR,
        description: "Retries wait twice as long each time.".into(),
        labels: vec!["network"],
        milestone: None,
        approved_by: vec![],
        approvals_required: 1,
        pipeline: Some(("success", None)),
        versions: vec![Version {
            files: vec![(path.into(), backoff)],
            ago: 26 * HOUR,
        }],
        discussions: vec![],
    }
}

fn draft_request() -> Request {
    let path = "app/src/main/kotlin/com/acme/payments/core/Money.kt";
    Request {
        iid: 405,
        title: "Format money by the user's locale".into(),
        author: YOU,
        reviewers: vec![WREN],
        branch: "feature/money-locale".into(),
        target: "main".into(),
        draft: true,
        conflicts: false,
        state: State::Opened,
        created: 2 * DAY,
        description: "Not ready: the locale comes from the settings screen, not built yet.".into(),
        labels: vec![],
        milestone: None,
        approved_by: vec![],
        approvals_required: 1,
        pipeline: Some(("running", None)),
        versions: vec![Version {
            files: vec![(
                path.into(),
                MONEY.replace(
                    "override fun toString(): String = \"$amount $currency\"",
                    "fun format(locale: java.util.Locale): String =\n        java.text.NumberFormat.getCurrencyInstance(locale).format(amount)",
                ),
            )],
            ago: 30 * HOUR,
        }],
        discussions: vec![Discussion {
            notes: vec![note(
                WREN,
                "Which locale wins when the device and the account disagree?",
                29 * HOUR,
            )],
            at: None,
            version: None,
            resolved: None,
        }],
    }
}

fn conflict_request() -> Request {
    Request {
        iid: 399,
        title: "Explain the README's build section".into(),
        author: SOREN,
        reviewers: vec![YOU, JUNIPER],
        branch: "docs/readme-build".into(),
        target: "main".into(),
        draft: false,
        conflicts: true,
        state: State::Opened,
        created: 4 * DAY,
        description: "".into(),
        labels: vec!["docs"],
        milestone: None,
        approved_by: vec![JUNIPER],
        approvals_required: 1,
        pipeline: None,
        versions: vec![Version {
            files: vec![(
                "README.md".into(),
                "# payments-service\n\nThe payments app's service layer.\n\n## Build\n\nRun `./gradlew build`: it compiles, tests and lints.\n".into(),
            )],
            ago: 4 * DAY,
        }],
        discussions: vec![],
    }
}

fn merged_request() -> Request {
    Request {
        iid: 390,
        title: "Round money half-even".into(),
        author: EMBER,
        reviewers: vec![YOU],
        branch: "fix/money-rounding".into(),
        target: "main".into(),
        draft: false,
        conflicts: false,
        state: State::Merged,
        created: 7 * DAY,
        description: "".into(),
        labels: vec![],
        milestone: None,
        approved_by: vec![YOU],
        approvals_required: 1,
        pipeline: Some(("success", None)),
        versions: vec![Version {
            files: vec![(
                "docs/money-rounding.md".into(),
                "Half-even, two places.\n".into(),
            )],
            ago: 6 * DAY,
        }],
        discussions: vec![],
    }
}

fn closed_request() -> Request {
    let mut r = merged_request();
    r.iid = 386;
    r.title = "Cache the exchange rates for a day".into();
    r.author = WREN;
    r.branch = "feature/rates-cache".into();
    r.state = State::Closed;
    r.created = 9 * DAY;
    r.versions[0].ago = 8 * DAY;
    r.versions[0].files = vec![("docs/rates.md".into(), "Cached for a day.\n".into())];
    r.discussions = vec![Discussion {
        notes: vec![note(
            EMBER,
            "Superseded by the rates service.",
            8 * DAY - HOUR,
        )],
        at: None,
        version: None,
        resolved: None,
    }];
    r
}

impl World {
    /// The everyday project: five commits on main, four open requests (one yours, a draft; one in conflict), one
    /// merged, two to-dos.
    pub fn typical() -> World {
        World {
            name: "typical".into(),
            files: base_files(),
            history: history(),
            requests: vec![
                retry_request(),
                login_request(),
                draft_request(),
                conflict_request(),
                merged_request(),
                closed_request(),
            ],
            todos: vec![
                Todo {
                    id: 1,
                    action: "review_requested",
                    who: KESTREL,
                    iid: 412,
                    ago: 26 * HOUR,
                    note: None,
                },
                Todo {
                    id: 2,
                    action: "directly_addressed",
                    who: JUNIPER,
                    iid: 398,
                    ago: 3 * HOUR,
                    // Her answer in the first discussion: the Inbox's pane shows it lit in its thread.
                    note: Some((0, 1)),
                },
            ],
            dirty: Vec::new(),
            ignored: vec![
                (".idea/workspace.xml".into(), "<project/>\n".into()),
                ("build/classes/Money.class".into(), "compiled\n".into()),
            ],
            fetched: false,
        }
    }

    /// A new project: its first commit, nothing to review.
    pub fn empty() -> World {
        World {
            name: "empty".into(),
            files: base_files(),
            history: Vec::new(),
            requests: Vec::new(),
            todos: Vec::new(),
            dirty: Vec::new(),
            ignored: Vec::new(),
            fetched: false,
        }
    }

    /// A busy project: forty open requests, made in code, every kind among them.
    pub fn many() -> World {
        let mut w = World::typical();
        w.name = "many".into();
        let kinds = ["Fix", "Add", "Refactor", "Remove", "Speed up", "Document"];
        let things = [
            "the transfer form",
            "currency rounding",
            "the retry policy",
            "sign-in errors",
            "the receipts list",
            "push notifications",
            "the account screen",
        ];
        for n in 0..40u64 {
            let author = TEAM[n as usize % TEAM.len()];
            let iid = 420 + n;
            w.requests.push(Request {
                iid,
                title: format!(
                    "{} {}",
                    kinds[n as usize % kinds.len()],
                    things[n as usize % things.len()]
                ),
                author: if n % 9 == 0 { YOU } else { author },
                reviewers: match n % 3 {
                    0 => vec![YOU],
                    1 => vec![YOU, TEAM[(n as usize + 1) % TEAM.len()]],
                    _ => vec![TEAM[(n as usize + 2) % TEAM.len()]],
                },
                branch: format!("feature/change-{iid}"),
                target: "main".into(),
                draft: n % 7 == 3,
                conflicts: n % 11 == 5,
                state: State::Opened,
                created: (n as i64 + 2) * 5 * HOUR,
                description: String::new(),
                labels: if n % 4 == 0 { vec!["android"] } else { vec![] },
                milestone: None,
                approved_by: if n % 5 == 0 { vec![author] } else { vec![] },
                approvals_required: 1 + (n % 2) as u32,
                pipeline: match n % 4 {
                    0 => Some(("success", None)),
                    1 => Some(("failed", Some("test"))),
                    2 => Some(("running", None)),
                    _ => None,
                },
                versions: vec![Version {
                    files: vec![(format!("notes/change-{iid}.md"), format!("Change {iid}.\n"))],
                    ago: (n as i64 + 1) * 4 * HOUR,
                }],
                discussions: (0..(n % 4))
                    .map(|k| Discussion {
                        notes: vec![note(
                            TEAM[(n + k) as usize % TEAM.len()],
                            "Looks right; one question on the naming.",
                            (n as i64 + 1) * 3 * HOUR - k as i64 * MIN,
                        )],
                        at: None,
                        version: None,
                        resolved: None,
                    })
                    .collect(),
            });
        }
        w
    }

    /// Everything as long as it gets: titles, names, branches, a description of many lines.
    pub fn long() -> World {
        let mut w = World::typical();
        w.name = "long".into();
        for r in &mut w.requests {
            r.title = format!(
                "{} — and while at it, the edge cases the first version left for later, the tests that cover them and the documentation that explains why",
                r.title
            );
            r.branch = format!(
                "{}-with-a-branch-name-much-longer-than-anyone-would-type",
                r.branch
            );
            r.author = MARLOWE;
            r.labels = vec![
                "android",
                "refactor",
                "needs-design-review",
                "blocked-by-backend",
                "sprint-48",
            ];
        }
        w
    }

    /// Request 398's description with links of every kind under its first line, as Design's (round 85): a commit, a
    /// request, an issue's key, a web address and a person.
    pub fn linked() -> World {
        let mut w = World::typical();
        w.name = "linked".into();
        if let Some(r) = w.requests.iter_mut().find(|r| r.iid == 398) {
            r.description = r.description.replacen(
                "\n\n",
                "\n\nBuilds on e98ee07 and keeps the retry from !412 working (PAY-412); the incident is at \
                 https://status.example.com/incidents/88. Asked for by @ember.\n\n",
                1,
            );
        }
        w
    }

    /// `linked`'s, with the Tasks fixture's PAY-412 in a branch's name and a commit's message, for a case that
    /// loads the Tasks plugin: a key in a description, a branch's name (Design round 89, A1) and `Refs` in a commit's
    /// Overview (round 89, B1), each a link with its card.
    pub fn keyed() -> World {
        let mut w = World::linked();
        w.name = "keyed".into();
        if let Some(r) = w.requests.iter_mut().find(|r| r.iid == 390) {
            r.branch = "fix/PAY-412-refund-rounding".into();
        }
        // ⌘K given the key says what an open request is to it (Design round 78, C3: `closes it`).
        if let Some(r) = w.requests.iter_mut().find(|r| r.iid == 405) {
            r.description.push_str("\n\nCloses PAY-412");
        }
        w.history.push((
            KESTREL,
            "Round a refund once, on the total\n\nHalf-even, after the parts are summed, so a three-way split adds \
             up.\n\nRefs PAY-412"
                .into(),
            vec![(
                "docs/refunds.md".into(),
                "# Refunds\n\nRounded once, half-even, on the total.\n".into(),
            )],
            2 * HOUR,
        ));
        w
    }

    /// Main and the requests' branches fetched from origin: Branches' Remote tab lists them (Design round 89, A2).
    pub fn with_fetched(mut self) -> World {
        self.name = format!("{}-fetched", self.name);
        self.fetched = true;
        self
    }

    /// One more merged request, yours, its last push yesterday: the merged list under Mine (Design round 87, A2).
    pub fn with_merged_mine(mut self) -> World {
        self.name = format!("{}-merged-mine", self.name);
        let mut r = merged_request();
        r.iid = 393;
        r.title = "Show the refund's currency on the receipt".into();
        r.author = YOU;
        r.reviewers = vec![KESTREL];
        r.approved_by = vec![KESTREL];
        r.branch = "feature/receipt-currency".into();
        r.created = 3 * DAY;
        r.versions[0].ago = DAY;
        r.versions[0].files = vec![(
            "docs/receipt.md".into(),
            "The currency beside the amount.\n".into(),
        )];
        self.requests.push(r);
        self
    }

    /// The working tree left with changes, as Branches and Code show them.
    pub fn with_changes(mut self) -> World {
        self.name = format!("{}-dirty", self.name);
        self.dirty = vec![
            (
                "app/src/main/kotlin/com/acme/payments/core/Money.kt".into(),
                MONEY.replace("HALF_EVEN", "HALF_UP"),
            ),
            ("docs/todo.md".into(), "- Ask about the locale\n".into()),
        ];
        self
    }

    /// Request 398 with a suggested change on its strings: Ember's note on `ERROR`, saying it as the app does
    /// (Design round 70, D1).
    pub fn with_suggestion(mut self) -> World {
        self.name = format!("{}-suggestion", self.name);
        if let Some(r) = self.requests.iter_mut().find(|r| r.iid == 398) {
            r.discussions.insert(
                0,
                Discussion {
                    notes: vec![note(
                        EMBER,
                        "Say it the way the rest of the app does:\n\n```suggestion:-0+0\n    const val ERROR = \"We couldn't sign you in\"\n```",
                        3 * HOUR,
                    )],
                    at: Some((
                        "app/src/main/kotlin/com/acme/payments/login/LoginStrings.kt".into(),
                        4,
                    )),
                    version: None,
                    resolved: None,
                },
            );
        }
        self
    }
}
