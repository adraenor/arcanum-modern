use crate::*;
use anyhow::{bail, Context};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::sync::{mpsc, LazyLock};
use url::Url;

use crate::packs::Loading;
use crate::source::{Feed, Source, LOCATION};
pub static COMMUNITY_URL: &str = "https://3r6pol811l.execute-api.eu-west-3.amazonaws.com";
const CHECK: Duration = Duration::from_secs(6);
const DOWNLOAD: Duration = Duration::from_secs(15 * 60);
#[cfg(test)]
use crate::source::{INDEX, SUMS};

#[derive(Deserialize)]
struct UpdateIndex {
    format: u32,
    tag: String,
    packages: Vec<Package>,
    #[serde(default)]
    notes: String,
}

#[derive(Clone, Debug, Deserialize)]
struct Package {
    target: String,
    archive: String,
    size: u64,
    sha256: String,
    manifest_sha256: String,
}

fn verified_index(data: &[u8], name: &str, sums: &[u8]) -> Result<UpdateIndex> {
    ensure!(
        hex::encode(Sha256::digest(data)) == archive_checksum(sums, name)?,
        "update index checksum mismatch"
    );
    let index: UpdateIndex = serde_json::from_slice(data)?;
    ensure!(
        index.format == 1 && version(&index.tag).is_some(),
        "invalid update index"
    );
    Ok(index)
}

fn select_package(
    data: &[u8],
    name: &str,
    tag: &str,
    target: &str,
    sums: &[u8],
) -> Result<Package> {
    let index = verified_index(data, name, sums)?;
    ensure!(index.tag == tag, "incompatible update index");
    package_for(index.packages, target, sums)
}

fn package_for(packages: Vec<Package>, target: &str, sums: &[u8]) -> Result<Package> {
    let mut matches = packages.into_iter().filter(|p| p.target == target);
    let package = matches.next().context("missing update target")?;
    let name = &package.archive;
    ensure!(
        matches.next().is_none()
            && !name.starts_with('.')
            && name.ends_with(".zip")
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
            && (1..=2 << 30).contains(&package.size)
            && package.sha256 == archive_checksum(sums, name)?
            && package.manifest_sha256.len() == 64
            && hex::decode(&package.manifest_sha256).is_ok(),
        "invalid update entry for {target}"
    );
    Ok(package)
}

pub fn version(tag: &str) -> Option<[u64; 3]> {
    if tag.len() > 64 {
        return None;
    }
    let mut parts = tag.strip_prefix('v').unwrap_or(tag).split('.');
    let mut numbers = [0; 3];
    for n in &mut numbers {
        let p = parts.next()?;
        if (p.len() > 1 && p.starts_with('0')) || !p.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        *n = p.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}
pub fn newer(current: &str, tag: &str) -> bool {
    version(current)
        .zip(version(tag))
        .is_some_and(|(a, b)| b > a)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Release {
    pub tag_name: String,
    #[serde(deserialize_with = "nullable_text")]
    pub body: String,
    #[serde(deserialize_with = "nullable_text")]
    published_at: String,
    draft: bool,
    prerelease: bool,
    assets: Option<Vec<Asset>>,
    // Never accept a download location from the API or the on-disk news cache.
    #[serde(skip)]
    direct: Option<(String, Package)>,
}

// GitHub can return null for an empty body or an unpublished date.
fn nullable_text<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

impl Release {
    pub fn preview(tag: &str, body: String) -> Self {
        Self {
            tag_name: tag.into(),
            body,
            ..Default::default()
        }
    }
    fn stable(&self) -> bool {
        !self.draft
            && !self.prerelease
            && !self.published_at.is_empty()
            && version(&self.tag_name).is_some()
    }
    fn asset(&self, repository: &str, name: &str) -> Result<&Asset> {
        let mut assets = self.assets.iter().flatten().filter(|a| a.name == name);
        let a = assets.next().context("missing release asset")?;
        ensure!(
            assets.next().is_none()
                && (1..=2 << 30).contains(&a.size)
                && a.browser_download_url
                    == format!("{repository}/releases/download/{}/{name}", self.tag_name),
            "invalid release asset: {name}"
        );
        Ok(a)
    }
}

fn recent(items: impl IntoIterator<Item = Release>) -> Vec<Release> {
    let mut by_version = BTreeMap::new();
    for mut item in items.into_iter().filter(Release::stable) {
        item.assets = None;
        item.direct = None;
        by_version
            .entry(version(&item.tag_name).unwrap())
            .or_insert(item);
    }
    by_version.into_values().rev().take(5).collect()
}

pub fn installed_version(root: &Path) -> Option<String> {
    read_manifest(root)
        .ok()
        .map(|m| m.version)
        .filter(|s| version(s).is_some())
}
pub fn cached_release(root: &Path) -> Option<Release> {
    serde_json::from_slice(&fs::read(root.join("ArcanumModern/launcher-release.json")).ok()?).ok()
}
pub fn load_history(root: &Path) -> Vec<Release> {
    let data = fs::read(root.join("ArcanumModern/launcher-history.json")).unwrap_or_default();
    recent(serde_json::from_slice::<Vec<Release>>(&data).unwrap_or_default())
}

fn redirect(base: &Url, location: &str) -> Result<Url> {
    let u = base.join(location)?;
    ensure!(
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && u.port().is_none()
            && (u.origin() == base.origin()
                || (base.host_str() == Some("github.com")
                    && matches!(
                        u.host_str(),
                        Some(
                            "release-assets.githubusercontent.com"
                                | "objects.githubusercontent.com"
                        )
                    ))),
        "unsafe redirect"
    );
    Ok(u)
}

/// This is the reason for an Offline update check, not a new job or phase.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum UpdateCheckIssue {
    #[default]
    Other,
    GithubRateLimited,
    GithubUnavailable,
}

#[derive(Debug)]
struct GithubCheckFailure {
    issue: UpdateCheckIssue,
    detail: String,
}
impl std::fmt::Display for GithubCheckFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GitHub update API: {}", self.detail)
    }
}
impl std::error::Error for GithubCheckFailure {}

fn github_status_issue(status: u16, remaining: Option<&str>, retry: Option<&str>) -> UpdateCheckIssue {
    match status {
        429 => UpdateCheckIssue::GithubRateLimited,
        403 if remaining.is_some_and(|value| value.trim() == "0")
            || retry.is_some_and(|value| value.trim().parse::<u64>().is_ok()) =>
            UpdateCheckIssue::GithubRateLimited,
        500..=599 => UpdateCheckIssue::GithubUnavailable,
        _ => UpdateCheckIssue::Other,
    }
}

fn github_transport_issue(kind: ureq::ErrorKind) -> UpdateCheckIssue {
    match kind {
        ureq::ErrorKind::Dns | ureq::ErrorKind::ConnectionFailed | ureq::ErrorKind::Io =>
            UpdateCheckIssue::GithubUnavailable,
        _ => UpdateCheckIssue::Other,
    }
}

fn request_error(github: bool, error: ureq::Error) -> anyhow::Error {
    if github {
        let (issue, detail) = match &error {
            ureq::Error::Status(status, response) => (
                github_status_issue(*status, response.header("X-RateLimit-Remaining"), response.header("Retry-After")),
                format!("HTTP {status}"),
            ),
            ureq::Error::Transport(transport) => (
                github_transport_issue(transport.kind()),
                format!("transport {:?}", transport.kind()),
            ),
        };
        if issue != UpdateCheckIssue::Other {
            return GithubCheckFailure { issue, detail }.into();
        }
    }
    error.into()
}

// Only explicit network I/O failures indicate unavailability. Decoder and
// framing errors (including malformed gzip and ambiguous EOF) are generic.
fn response_read_error(github: bool, error: std::io::Error) -> anyhow::Error {
    use std::io::ErrorKind;
    if github && matches!(error.kind(),
        ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::ConnectionReset
        | ErrorKind::ConnectionAborted | ErrorKind::NotConnected
        | ErrorKind::ConnectionRefused | ErrorKind::BrokenPipe)
    {
        GithubCheckFailure {
            issue: UpdateCheckIssue::GithubUnavailable,
            detail: "response read failed".into(),
        }.into()
    } else {
        error.into()
    }
}

fn request_timeout(github: bool) -> anyhow::Error {
    if github {
        GithubCheckFailure {
            issue: UpdateCheckIssue::GithubUnavailable,
            detail: "request timed out".into(),
        }.into()
    } else {
        anyhow::anyhow!("request timed out")
    }
}

/// Keep diagnostics useful without writing response bodies, signed URLs or headers.
fn check_diagnostic(error: &anyhow::Error, github: bool) -> String {
    if github {
        if let Some(failure) = error.downcast_ref::<GithubCheckFailure>() {
            return failure.to_string();
        }
    }
    if let Some(error) = error.downcast_ref::<ureq::Error>() {
        return match error {
            ureq::Error::Status(status, _) => format!("update check HTTP {status}"),
            ureq::Error::Transport(transport) => format!("update check transport {:?}", transport.kind()),
        };
    }
    if error.downcast_ref::<serde_json::Error>().is_some() {
        return "update check: invalid metadata JSON".into();
    }
    "update check: source or response unavailable or invalid".into()
}

fn get(url: &str, deadline: Instant) -> Result<ureq::Response> {
    let mut url = Url::parse(url)?;
    ensure!(url.scheme() == "https", "HTTPS required");
    let client = ureq::AgentBuilder::new().redirects(0).build();
    for _ in 0..=5 {
        let github = url.host_str() == Some("api.github.com");
        let left = deadline
            .checked_duration_since(Instant::now())
            .ok_or_else(|| request_timeout(github))?;
        let response = client
            .get(url.as_str())
            .timeout(left)
            .set(
                "User-Agent",
                &format!("Arcanum-Renaissance-Launcher/{BUILD_VERSION}"),
            )
            .set(
                "Accept",
                if url.host_str() == Some("api.github.com") {
                    "application/vnd.github+json"
                } else {
                    "*/*"
                },
            )
            .call().map_err(|error| request_error(github, error))?;
        match response.status() {
            200 => return Ok(response),
            301 | 302 | 303 | 307 | 308 => {
                url = redirect(
                    &url,
                    response.header("Location").context("missing redirect")?,
                )?
            }
            status => bail!("HTTP {status}"),
        }
    }
    bail!("too many redirects")
}

// Keep Play responsive during a blocked DNS lookup or read. Only the caller
// touches staging files. Dropping the receiver stops the producer on its next send.
fn stream(
    url: &str,
    limit: u64,
    timeout: Duration,
    cancelled: impl Fn() -> bool,
    loading: &Loading,
    mut consume: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    ensure!(!cancelled(), "cancelled");
    let deadline = Instant::now() + timeout;
    // GitHub API redirects are restricted to its own origin by redirect().
    let github = Url::parse(url).ok().is_some_and(|url| url.host_str() == Some("api.github.com"));
    let url = url.to_owned();
    let (tx, rx) = mpsc::sync_channel(2);
    loading.begin(0);
    let expected = loading.clone();
    thread::spawn(move || {
        let produce = || -> Result<()> {
            let response = get(&url, deadline)?;
            let length = response.header("Content-Length").and_then(|length| length.parse().ok());
            expected.begin(length.unwrap_or(0));
            let mut reader = response.into_reader().take(limit + 1);
            let mut buf = [0; 65536];
            loop {
                let n = reader.read(&mut buf).map_err(|error| response_read_error(github, error))?;
                if n == 0 || tx.send(Ok(buf[..n].to_vec())).is_err() {
                    break;
                }
            }
            Ok(())
        };
        let _ = tx.send(produce().map(|_| Vec::new()));
    });
    let mut total = 0;
    loop {
        ensure!(!cancelled(), "cancelled");
        let left = deadline
            .checked_duration_since(Instant::now())
            .ok_or_else(|| request_timeout(github))?;
        let chunk = match rx.recv_timeout(left.min(Duration::from_millis(50))) {
            Ok(result) => result?,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => bail!("request failed"),
        };
        if chunk.is_empty() {
            return Ok(());
        }
        total += chunk.len() as u64;
        ensure!(total <= limit, "response too large");
        loading.add(chunk.len() as u64);
        consume(&chunk)?;
    }
}

pub fn read_remote(
    url: &str,
    limit: u64,
    timeout: Duration,
    cancelled: impl Fn() -> bool,
    loading: &Loading,
) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    stream(url, limit, timeout, cancelled, loading, |chunk| {
        bytes.extend_from_slice(chunk);
        Ok(())
    })?;
    Ok(bytes)
}

pub(crate) fn archive_checksum(data: &[u8], name: &str) -> Result<String> {
    let mut digest = None;
    for line in String::from_utf8_lossy(data).lines() {
        let mut fields = line.split_whitespace();
        if let (Some(hash), Some(file), None) = (fields.next(), fields.next(), fields.next()) {
            if file.strip_prefix('*').unwrap_or(file) == name {
                ensure!(
                    digest.is_none() && hash.len() == 64 && hex::decode(hash).is_ok(),
                    "invalid archive checksum"
                );
                digest = Some(hash.to_ascii_lowercase());
            }
        }
    }
    digest.context("archive checksum missing")
}

impl App {
    fn request(
        &self,
        url: &str,
        limit: u64,
        timeout: Duration,
        consume: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<()> {
        #[cfg(test)]
        if let Some(issue) = self.update_check_failures.get(url) {
            return Err(GithubCheckFailure { issue: *issue, detail: "fixture".into() }.into());
        }
        #[cfg(test)]
        if !self.responses.is_empty() {
            let bytes = self.responses.get(url).context("unexpected test request")?;
            ensure!(bytes.len() as u64 <= limit, "response too large");
            let mut consume = consume;
            for chunk in bytes.chunks(65536) {
                consume(chunk)?;
            }
            return Ok(());
        }
        stream(url, limit, timeout, || self.cancelled(), &Loading::default(), consume)
    }

    fn fetch(&self, url: &str, limit: u64, timeout: Duration) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.request(url, limit, timeout, |chunk| {
            bytes.extend_from_slice(chunk);
            Ok(())
        })?;
        Ok(bytes)
    }

    pub fn download(&self, r: &Release, path: &Path) -> Result<String> {
        if let Some((base, package)) = &r.direct {
            return self.download_package(path, &format!("{base}/{}", package.archive), package);
        }
        let source = self.source.get().context("missing release source")?;
        let repo = &source.repository;
        let checksums = r.asset(repo, &source.checksums)?;
        let sums = self.fetch(&checksums.browser_download_url, 64 << 10, DOWNLOAD)?;
        let index = r.asset(repo, &source.index)?;
        let data = self.fetch(&index.browser_download_url, 64 << 10, DOWNLOAD)?;
        ensure!(data.len() as u64 == index.size, "invalid update index size");
        let package = select_package(&data, &source.index, &r.tag_name, TARGET, &sums)?;
        let archive = r.asset(repo, &package.archive)?;
        ensure!(archive.size == package.size, "update archive size mismatch");
        self.download_package(path, &archive.browser_download_url, &package)
    }

    fn download_package(&self, path: &Path, url: &str, package: &Package) -> Result<String> {
        let mut output = private_file(path, true)?;
        let mut hash = Sha256::new();
        let mut done = 0;
        let write = |chunk: &[u8]| -> Result<()> {
            output.write_all(chunk)?;
            hash.update(chunk);
            done += chunk.len() as u64;
            self.set(|v| v.percent = (done * 100 / package.size) as i32);
            Ok(())
        };
        self.request(url, package.size, DOWNLOAD, write)?;
        output.sync_all()?;
        ensure!(
            done == package.size && hex::encode(hash.finalize()) == package.sha256,
            "download checksum mismatch"
        );
        Ok(package.manifest_sha256.clone())
    }

    fn history(&self, api: &str) -> Result<Vec<Release>> {
        let deadline = Instant::now() + CHECK;
        let mut result = Vec::new();
        for page in 1.. {
            let left = deadline
                .checked_duration_since(Instant::now())
                .context("history timeout")?;
            let batch: Vec<Release> = serde_json::from_slice(&self.fetch(
                &format!("{api}?per_page=30&page={page}"),
                4 << 20,
                left,
            )?)?;
            let last = batch.len() < 30;
            result = recent(result.into_iter().chain(batch));
            if last || result.len() == 5 {
                break;
            }
        }
        Ok(result)
    }

    fn resolve_source(&self) -> Result<&Source> {
        if let Some(source) = self.source.get() {
            return Ok(source);
        }
        let source = Source::parse(&self.fetch(LOCATION, 8192, CHECK)?)?;
        Ok(self.source.get_or_init(|| source))
    }

    fn latest(&self) -> Result<Release> {
        let source = self.resolve_source()?;
        let (release, history) = match &source.feed {
            Feed::Github { api } => {
                let release: Release = serde_json::from_slice(&self.fetch(
                    &format!("{api}/latest"),
                    4 << 20,
                    CHECK,
                )?)?;
                ensure!(release.stable(), "not a published stable release");
                let history = self.history(api).unwrap_or_else(|e| {
                    self.record(format!("release history: {}", check_diagnostic(&e, true)));
                    let old = load_history(&self.root);
                    if old.is_empty() {
                        cached_release(&self.root).into_iter().collect()
                    } else {
                        old
                    }
                });
                (release, history)
            }
            Feed::Directory { base } => {
                let data = self.fetch(&format!("{base}/{}", source.index), 64 << 10, CHECK)?;
                let sums = self.fetch(&format!("{base}/{}", source.checksums), 64 << 10, CHECK)?;
                let index = verified_index(&data, &source.index, &sums)?;
                let package = package_for(index.packages, TARGET, &sums)?;
                let release = Release {
                    tag_name: index.tag,
                    body: index.notes,
                    published_at: "stable".into(),
                    direct: Some((base.clone(), package)),
                    ..Default::default()
                };
                (release, load_history(&self.root))
            }
        };
        let items = recent(std::iter::once(release.clone()).chain(history));
        self.set(|v| {
            v.tag = release.tag_name.clone();
            v.notes = history_text(&items).into();
        });
        let dir = self.root.join("ArcanumModern");
        let _ = write_private(
            &dir.join("launcher-history.json"),
            serde_json::to_vec(&items)?,
        );
        let _ = write_private(
            &dir.join("launcher-release.json"),
            serde_json::to_vec(&release)?,
        );
        Ok(release)
    }

    // The diagnostic may block on local I/O. Publish under the same state
    // mutex used by cancel(), so cancellation during logging wins.
    fn finish_update_check_failure(&self, issue: UpdateCheckIssue, record: impl FnOnce()) {
        record();
        self.set(|v| {
            if self.cancelled() {
                v.phase = Phase::Skipped;
                v.update_check_issue = UpdateCheckIssue::Other;
            } else {
                v.phase = Phase::Offline;
                v.update_check_issue = issue;
            }
        });
    }

    pub fn update(&self) {
        self.set(|v| v.update_check_issue = UpdateCheckIssue::Other);
        if let Err(e) = recover_install(&self.root) {
            self.record(e);
            self.set_phase(Phase::RecoveryFailed);
            return;
        }
        if let Some(installed) = installed_version(&self.root) {
            self.set(|v| v.installed = installed.clone());
            if self.resume.as_ref() == Some(&installed) {
                self.set(|v| {
                    v.phase = Phase::Updated;
                    v.percent = 100;
                });
                // Refresh links and the pack catalogue without rechecking the game.
                if let Err(e) = self.resolve_source() {
                    self.record(e);
                }
                self.log(format!(
                    "restart resumed version={installed} build={BUILD_VERSION}"
                ));
                return;
            }
        }
        let release = match self.latest() {
            Ok(r) => r,
            Err(e) => {
                if self.cancelled() {
                    self.set_phase(Phase::Skipped);
                } else {
                    // A CDN discovery or directory-feed failure must not be called a GitHub outage.
                    let github = self.source.get().is_some_and(|source| matches!(&source.feed, Feed::Github { .. }));
                    let issue = if github {
                        e.downcast_ref::<GithubCheckFailure>().map_or(UpdateCheckIssue::Other, |failure| failure.issue)
                    } else {
                        UpdateCheckIssue::Other
                    };
                    self.finish_update_check_failure(issue, || self.record(check_diagnostic(&e, github)));
                }
                return;
            }
        };
        if !newer(&self.snapshot().installed, &release.tag_name) {
            self.set_phase(Phase::Current);
            return;
        }
        if let Err(e) = self.install_release(&release) {
            if self.cancelled() {
                self.set_phase(Phase::Skipped);
                return;
            }
            self.record(e);
            if let Err(e) = recover_install(&self.root) {
                self.record(e);
                self.set_phase(Phase::RecoveryFailed);
            } else {
                self.set_phase(Phase::UpdateFailed);
            }
        }
    }
}

pub fn valid_feedback_email(email: &str) -> bool {
    // Keep the accepted mailbox syntax in sync with community-service/handler.py.
    static MAILBOX: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(concat!(
            r"^[A-Za-z0-9!#$%&'*+/=?^_`{|}~-]+(?:\.[A-Za-z0-9!#$%&'*+/=?^_`{|}~-]+)*",
            r"@[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?",
            r"(?:\.[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?)+$",
        )).unwrap()
    });
    let email = email.trim_matches(' ');
    email.is_empty() || (email.len() <= 254
        && email.find('@').is_some_and(|at| at <= 64)
        && MAILBOX.is_match(email))
}

fn feedback_payload(message: &str, email: &str) -> Result<serde_json::Value> {
    let message = message.trim();
    ensure!(
        (10..=2000).contains(&message.chars().count()),
        "feedback must contain 10 to 2000 characters"
    );
    let mut payload = serde_json::json!({"message":message,"version":BUILD_VERSION});
    let email = email.trim_matches(' ');
    if !email.is_empty() {
        ensure!(valid_feedback_email(email), "invalid reply address");
        payload["email"] = email.into();
    }
    Ok(payload)
}
pub fn send_feedback(message: &str, email: &str) -> Result<()> {
    let payload = feedback_payload(message, email)?;
    post_feedback(COMMUNITY_URL, payload, |request, body| {
        request.send_json(body)
    })
}

fn post_feedback(
    base: &str,
    payload: serde_json::Value,
    send: impl FnOnce(
        ureq::Request,
        serde_json::Value,
    ) -> std::result::Result<ureq::Response, ureq::Error>,
) -> Result<()> {
    let url = Url::parse(base)?;
    ensure!(
        url.scheme() == "https"
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "community service unavailable"
    );
    let client = ureq::AgentBuilder::new()
        .https_only(true)
        .redirects(0)
        .timeout(Duration::from_secs(5))
        .build();
    let request = client
        .post(&format!("{}/feedback", base.trim_end_matches('/')))
        .set("User-Agent", "ArcanumRenaissance");
    let response =
        send(request, payload).map_err(|_| anyhow::anyhow!("community service unreachable"))?;
    ensure!(
        (200..300).contains(&response.status()),
        "community request rejected"
    );
    Ok(())
}
pub fn community_notice(language: &str) -> String {
    let delivery = localized(
        language,
        "Le bouton Envoyer transmet votre message et la version du lanceur au développeur d’Arcanum Renaissance via Amazon Web Services. Si vous indiquez une adresse e-mail, le développeur pourra vous y répondre. Seule sa boîte mail conserve votre message et votre adresse éventuelle.",
        "Clicking Send emails your message and launcher version to the Arcanum Renaissance developer through Amazon Web Services. If you enter an email address, the developer can reply to it. Your message and any address you provide are kept only in the developer’s mailbox.",
    );
    let privacy = localized(
        language,
        "N’incluez pas de données personnelles dans le message. Aucun journal, fichier de sauvegarde ou identifiant de votre ordinateur n’est joint. La connexion nécessite votre adresse IP, mais le service ne la conserve pas dans ses journaux applicatifs.",
        "Keep personal information out of the message. No logs, saves or computer identifiers are attached. The connection requires your IP address, but the feedback service does not record it in application logs.",
    );
    let draft = localized(
        language,
        "Un message non envoyé reste uniquement sur cet ordinateur, sans l’adresse, jusqu’à ce que vous l’envoyiez ou l’effaciez.",
        "An unsent message is kept only on this computer, without the address, until you send or clear it.",
    );
    format!("{delivery}\r\n\r\n{privacy}\r\n\r\n{draft}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn github_update_check_classifies_only_confirmed_responses() -> Result<()> {
        use UpdateCheckIssue::*;
        // 403 alone means forbidden, not necessarily a rate limit.
        for (status, remaining, retry, expected) in [
            (403, None, None, Other),
            (403, Some("1"), None, Other),
            (403, Some("0"), None, GithubRateLimited),
            (403, None, Some("60"), GithubRateLimited),
            (403, None, Some("not a delay"), Other),
            (429, None, None, GithubRateLimited),
            (500, None, None, GithubUnavailable),
            (503, None, None, GithubUnavailable),
            (404, None, None, Other),
            (401, None, None, Other),
        ] {
            assert_eq!(github_status_issue(status, remaining, retry), expected);
        }
        // Exercise the same ureq mapping used by get(), with a real parsed header.
        let response: ureq::Response = "HTTP/1.1 403 Forbidden\r\nX-RateLimit-Remaining: 0\r\nContent-Length: 0\r\n\r\n".parse()?;
        let error = request_error(true, ureq::Error::Status(403, response));
        assert_eq!(error.downcast_ref::<GithubCheckFailure>().unwrap().issue, GithubRateLimited);
        let response = ureq::Response::new(503, "unavailable", "private response body")?;
        let error = request_error(false, ureq::Error::Status(503, response));
        assert!(error.downcast_ref::<GithubCheckFailure>().is_none()); // CDN is not the GitHub API
        assert_eq!(check_diagnostic(&error, false), "update check HTTP 503");
        assert!(!check_diagnostic(&error, false).contains("private"));
        let error = request_error(true, ureq::Error::from(std::io::Error::new(std::io::ErrorKind::TimedOut, "private URL")));
        assert_eq!(error.downcast_ref::<GithubCheckFailure>().unwrap().issue, GithubUnavailable);
        assert!(!check_diagnostic(&error, true).contains("private"));
        assert_eq!(github_transport_issue(ureq::ErrorKind::InvalidUrl), Other);
        assert_eq!(github_transport_issue(ureq::ErrorKind::ProxyUnauthorized), Other);
        assert_eq!(request_timeout(true).downcast_ref::<GithubCheckFailure>().unwrap().issue, GithubUnavailable);
        assert!(request_timeout(false).downcast_ref::<GithubCheckFailure>().is_none());
        Ok(())
    }

    #[test]
    fn github_update_check_retry_recovers_and_cancellation_is_not_offline() -> Result<()> {
        use UpdateCheckIssue::*;
        let _labels = TEST_LABELS.lock().unwrap();
        let latest = "https://api.github.com/repos/adraenor/arcanum-modern/releases/latest";
        let history = "https://api.github.com/repos/adraenor/arcanum-modern/releases?per_page=30&page=1";
        for issue in [GithubRateLimited, GithubUnavailable] {
            let tmp = tempfile::tempdir()?;
            let mut app = App::new(tmp.path().into(), vec![], false);
            let original = app.snapshot().installed;
            {
                let fixture = Arc::get_mut(&mut app).unwrap();
                fixture.responses.insert(LOCATION.into(), crate::source::GITHUB_FIXTURE.to_vec());
                fixture.update_check_failures.insert(latest.into(), issue);
            }
            app.update();
            assert_eq!(app.phase(), Phase::Offline);
            assert_eq!(app.snapshot().update_check_issue, issue);
            assert_eq!(app.snapshot().installed, original);
            app.set(|v| v.ready = true); // the existing preparation worker has completed
            assert_eq!(app.snapshot().again().map(|again| again.command()), Some("again:start"));
            let (warning, first, second) = crate::window::status_lines(&app.snapshot(), "en", false, false);
            assert!(warning && first.contains("GitHub") && second.contains("Try again later") && second.contains("play now"));
            app.try_again("again:start");
            assert_eq!(app.phase(), Phase::Checking);
            assert!(app.snapshot().start_again);
            assert!(app.snapshot().again().is_none());
            let state = app.snapshot();
            app.try_again("again:start");
            assert_eq!(app.snapshot(), state); // no second retry while busy
            {
                let fixture = Arc::get_mut(&mut app).unwrap();
                fixture.update_check_failures.clear();
                fixture.responses.insert(latest.into(), serde_json::to_vec(&json!({
                    "tag_name":format!("v{BUILD_VERSION}"),"published_at":"today","body":"fixture"
                }))?);
                fixture.responses.insert(history.into(), b"[]".to_vec());
            }
            app.update();
            assert_eq!(app.phase(), Phase::Current);
            assert_eq!(app.snapshot().update_check_issue, Other);
            assert_eq!(app.snapshot().installed, original);
        }
        let tmp = tempfile::tempdir()?;
        let mut app = App::new(tmp.path().into(), vec![], false);
        {
            let fixture = Arc::get_mut(&mut app).unwrap();
            fixture.responses.insert(LOCATION.into(), crate::source::GITHUB_FIXTURE.to_vec());
            fixture.update_check_failures.insert(latest.into(), GithubRateLimited);
        }
        app.cancel_update.store(true, Ordering::Release);
        app.update();
        assert_eq!(app.phase(), Phase::Skipped);
        assert_eq!(app.snapshot().update_check_issue, Other);
        Ok(())
    }

    #[test]
    fn github_update_check_unknown_source_and_invalid_json_remain_generic() -> Result<()> {
        let latest = "https://api.github.com/repos/adraenor/arcanum-modern/releases/latest";
        let tmp = tempfile::tempdir()?;
        let mut app = App::new(tmp.path().into(), vec![], false);
        {
            let fixture = Arc::get_mut(&mut app).unwrap();
            fixture.responses.insert(LOCATION.into(), crate::source::GITHUB_FIXTURE.to_vec());
            fixture.responses.insert(latest.into(), b"invalid JSON".to_vec());
        }
        app.update();
        assert_eq!(app.phase(), Phase::Offline);
        assert_eq!(app.snapshot().update_check_issue, UpdateCheckIssue::Other);
        // Even a typed fixture error on CDN discovery is not evidence that the GitHub feed failed.
        let tmp = tempfile::tempdir()?;
        let mut app = App::new(tmp.path().into(), vec![], false);
        Arc::get_mut(&mut app).unwrap().update_check_failures.insert(LOCATION.into(), UpdateCheckIssue::GithubUnavailable);
        app.update();
        assert_eq!(app.phase(), Phase::Offline);
        assert_eq!(app.snapshot().update_check_issue, UpdateCheckIssue::Other);
        Ok(())
    }

    #[test]
    fn github_update_check_cancel_during_diagnostic_wins() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let app = App::new(tmp.path().into(), vec![], false);
        assert!(!app.cancelled());
        app.finish_update_check_failure(UpdateCheckIssue::GithubRateLimited, || {
            // Exactly after error classification and before failure publication,
            // simulate cancellation while the synchronous diagnostic is pending.
            app.cancel();
        });
        assert_eq!(app.phase(), Phase::Skipped);
        assert_eq!(app.snapshot().update_check_issue, UpdateCheckIssue::Other);
        Ok(())
    }

    #[test]
    fn github_update_check_response_decode_error_remains_generic() -> Result<()> {
        use std::io::ErrorKind;
        // ureq's actual gzip reader rejects a complete, malformed header.
        let response: ureq::Response = "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: 16\r\n\r\nnot-a-gzip-body!".parse()?;
        let mut reader = response.into_reader();
        let mut buffer = Vec::new();
        let error = reader.read_to_end(&mut buffer).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidInput);
        assert!(response_read_error(true, error).downcast_ref::<GithubCheckFailure>().is_none());
        for kind in [ErrorKind::InvalidData, ErrorKind::UnexpectedEof, ErrorKind::Other] {
            assert!(response_read_error(true, std::io::Error::from(kind)).downcast_ref::<GithubCheckFailure>().is_none());
        }
        for kind in [ErrorKind::TimedOut, ErrorKind::ConnectionReset] {
            let err = response_read_error(true, std::io::Error::from(kind));
            assert_eq!(err.downcast_ref::<GithubCheckFailure>().unwrap().issue, UpdateCheckIssue::GithubUnavailable);
            assert!(response_read_error(false, std::io::Error::from(kind)).downcast_ref::<GithubCheckFailure>().is_none());
        }
        Ok(())
    }

    #[test]
    fn github_update_check_localized_status_lines() {
        let _labels = TEST_LABELS.lock().unwrap();
        for language in ["en", "fr", "es", "ru", "uk", "it", "de", "pl", "ja"] {
            let v = View {
                phase: Phase::Offline,
                update_check_issue: UpdateCheckIssue::GithubRateLimited,
                ..Default::default()
            };
            let limited = crate::text::status_text(&v, language);
            let (first, second) = crate::window::sentences(&limited);
            assert!(first.contains("GitHub") && !second.is_empty(), "{language}: {limited}");
            let unavailable = crate::text::status_text(&View {
                update_check_issue: UpdateCheckIssue::GithubUnavailable,
                ..v
            }, language);
            let (first, second) = crate::window::sentences(&unavailable);
            assert!(first.contains("GitHub") && !second.is_empty(), "{language}: {unavailable}");
            assert_ne!(limited, unavailable);
        }
    }

    #[test]
    fn stable_versions_only() {
        for bad in [
            "",
            "v1.2",
            "v01.2.3",
            "v1.2.3-beta",
            "../../bad",
            "1.2.-1",
            "1.2.18446744073709551616",
            "1.+2.0",
        ] {
            assert!(version(bad).is_none());
        }
        for tag in ["2.0.2", "v2.1.0", "3.0.0"] {
            assert!(newer("v2.0.1", tag));
        }
        for tag in ["v2.0.1", "v1.9.9", "2.0.0"] {
            assert!(!newer("2.0.1", tag));
        }
        let draft: Release =
            serde_json::from_str(r#"{"tag_name":"v3.0.0","published_at":null,"body":null}"#)
                .unwrap();
        assert!(!draft.stable() && draft.body.is_empty());
        let mut r = Release::preview("v2.1.0", "Notes".into());
        assert!(!r.stable());
        r.published_at = "today".into();
        assert!(r.stable());
        r.draft = true;
        assert!(!r.stable());
        r.draft = false;
        r.prerelease = true;
        assert!(!r.stable());
    }

    #[test]
    fn update_index_requires_matching_unique_assets() -> Result<()> {
        let package = json!({"target":TARGET, "archive":"other.zip", "size":1,
            "sha256":"a".repeat(64), "manifest_sha256":"b".repeat(64)});
        let select = |entries: serde_json::Value| {
            let data = json!({"format":1,"tag":"v2.0.2","packages":entries}).to_string();
            let sums = format!(
                "{}  {INDEX}\n{}  other.zip\n",
                hex::encode(Sha256::digest(&data)),
                "a".repeat(64)
            );
            select_package(data.as_bytes(), INDEX, "v2.0.2", TARGET, sums.as_bytes())
        };
        assert_eq!(select(json!([package]))?.archive, "other.zip");
        assert!(select(json!([])).is_err());
        assert!(select(json!([package, package])).is_err());
        for (field, invalid) in [
            ("target", json!("unknown")),
            ("archive", json!("../other.zip")),
            ("size", json!(0)),
            ("sha256", json!("b".repeat(64))),
            ("manifest_sha256", json!("abc")),
        ] {
            let mut bad = package.clone();
            bad[field] = invalid;
            assert!(select(json!([bad])).is_err(), "{field}");
        }
        Ok(())
    }

    #[test]
    #[ignore = "downloads the latest public runtime to a temporary directory"]
    fn live_update_source() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let app = App::new(dir.path().into(), vec![], false);
        let release = app.latest()?;
        let archive = dir.path().join("runtime.zip");
        let expected = app.download(&release, &archive)?;
        let mut zip = zip::ZipArchive::new(fs::File::open(archive)?)?;
        let mut raw = Vec::new();
        zip.by_name(install::MANIFEST)?.read_to_end(&mut raw)?;
        assert_eq!(hex::encode(Sha256::digest(&raw)), expected);
        let manifest: serde_json::Value = serde_json::from_slice(&raw)?;
        assert_eq!(manifest["target"], TARGET);
        assert_eq!(manifest["version"], release.tag_name.trim_start_matches('v'));
        println!("Verified {TARGET} {} via {LOCATION}", release.tag_name);
        Ok(())
    }

    #[test]
    fn release_index() -> Result<()> {
        let Some(dir) = std::env::var_os("RENAISSANCE_UPDATE_DIR") else {
            return Ok(());
        };
        let root = Path::new(&dir);
        let index = fs::read(root.join(INDEX))?;
        let sums = fs::read(root.join(SUMS))?;
        let tag = format!("v{BUILD_VERSION}");
        for target in [
            "windows-x86_64",
            "linux-x86_64",
            "macos-arm64",
            "macos-x86_64",
        ] {
            let package = select_package(&index, INDEX, &tag, target, &sums)?;
            let path = root.join(package.archive);
            assert_eq!(path.metadata()?.len(), package.size);
            assert_eq!(install::file_hash(&path)?, package.sha256);
            let mut zip = zip::ZipArchive::new(fs::File::open(path)?)?;
            let mut raw = Vec::new();
            zip.by_name(install::MANIFEST)?.read_to_end(&mut raw)?;
            assert_eq!(hex::encode(Sha256::digest(raw)), package.manifest_sha256);
        }
        Ok(())
    }

    #[test]
    fn platform_checksums_and_repository() -> Result<()> {
        const RELEASES_URL: &str = "https://github.com/adraenor/arcanum-modern/releases";
        let repo = "https://github.com/adraenor/arcanum-modern";
        let name = "renamed-package.zip";
        {
            let line = format!("{} *{name}\n", "A".repeat(64));
            assert_eq!(archive_checksum(line.as_bytes(), name)?, "a".repeat(64));
            for bad in [
                "".into(),
                line.repeat(2),
                line.replace(name, "other.zip"),
                line.replace('A', "z"),
            ] {
                assert!(archive_checksum(bad.as_bytes(), name).is_err());
            }
        }
        let mut r = Release::preview("v2.0.1", String::new());
        let mut asset = Asset {
            name: name.into(),
            browser_download_url: format!("{RELEASES_URL}/download/v2.0.1/{name}"),
            size: 1,
        };
        r.assets = Some(vec![asset.clone(), asset.clone()]);
        assert!(r.asset(repo, name).is_err());
        asset.browser_download_url = asset.browser_download_url.replace("adraenor", "other");
        r.assets = Some(vec![asset]);
        assert!(r.asset(repo, name).is_err());
        let base = Url::parse(RELEASES_URL)?;
        for bad in [
            "http://github.com/download",
            "https://example.com",
            "https://user@github.com",
            "https://github.com:555/path",
            "//github.com.other",
        ] {
            assert!(redirect(&base, bad).is_err());
        }
        for origin in [LOCATION, "https://mirror.example/latest/index.json"] {
            let from = Url::parse(origin)?;
            redirect(&from, "/stable/index.json")?;
            assert!(redirect(&from, "https://github.com/other/project").is_err());
            assert!(redirect(&from, "https://release-assets.githubusercontent.com/other").is_err());
        }
        redirect(
            &base,
            "https://release-assets.githubusercontent.com/download",
        )?;
        assert!(read_remote(RELEASES_URL, 1, CHECK, || true, &Loading::default()).is_err());
        Ok(())
    }

    #[test]
    fn short_release_keeps_the_previous_highlight_visible() {
        let history = history_text(&[
            Release::preview("v2.6.1", "**Game language** menu.\n".into()),
            Release::preview("v2.6.0", "## Expert AI\n\nDetails".into()),
        ]);
        assert_eq!(history.text.lines().next(), Some("v2.6.1 · Game language menu."));
        assert_eq!(history.text.lines().nth(3), Some("Expert AI"));
    }

    #[test]
    fn history_pagination_and_old_offline_cache() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let data = root.join("ArcanumModern");
        fs::create_dir(&data)?;
        let cached = json!({"tag_name":"v2.0.7","body":"old","assets":null,"published_at":"today","prerelease":false,"draft":false});
        fs::write(data.join("launcher-release.json"), cached.to_string())?;
        let mut app = App::new(root.into(), vec![], false);
        assert_eq!(app.snapshot().notes.text, "old");
        let responses = &mut Arc::get_mut(&mut app).unwrap().responses;
        let drafts =
            vec![json!({"tag_name":"v9.0.0","published_at":"today","prerelease":true}); 30];
        responses.insert(
            "api?per_page=30&page=1".into(),
            serde_json::to_vec(&drafts)?,
        );
        let batch:Vec<_>=(0..7).map(|i|json!({"tag_name":format!("v2.0.{i}"),"published_at":"today","body":"## Changes"})).collect();
        responses.insert("api?per_page=30&page=2".into(), serde_json::to_vec(&batch)?);
        let items = app.history("api")?;
        assert_eq!(items.len(), 5);
        assert_eq!(items[0].tag_name, "v2.0.6");
        assert_eq!(items[4].tag_name, "v2.0.2");
        assert_eq!(history_text(&items).text.matches("Changes").count(), 5);
        fs::write(
            data.join("launcher-history.json"),
            serde_json::to_vec(&items)?,
        )?;
        let app = App::new(root.into(), vec![], false);
        assert_eq!(app.snapshot().notes.as_ref(), &history_text(&items));
        let mut fresh = items[0].clone();
        fresh.body = "revised".into();
        assert_eq!(
            recent(std::iter::once(fresh).chain(items))[0].body,
            "revised"
        );
        assert_eq!(
            release_text("# Changes\n\n- **Portraits** and [details](https://example.com)").text,
            "Changes\n\n• Portraits and details (https://example.com)"
        );
        Ok(())
    }

    #[test]
    fn feedback_is_private_and_never_redirects() -> Result<()> {
        for invalid in ["", "court", &"é".repeat(2001)] {
            assert!(feedback_payload(invalid, "").is_err());
        }
        assert!(feedback_payload(&"é".repeat(2000), "").is_ok());
        let payload = feedback_payload("  Un retour de test.  ", "   ")?;
        assert_eq!(
            payload,
            json!({"message":"Un retour de test.","version":BUILD_VERSION})
        );
        let address = "player+news@my-game.example.org";
        assert_eq!(
            feedback_payload("Un retour de test.", &format!(" {address} "))?,
            json!({"message":"Un retour de test.","version":BUILD_VERSION,"email":address})
        );
        for invalid in [
            "invalid", "a@b", "a@-example.com", "a..b@example.org", "a@b.com,c@d.com",
            "a@b.com\r\nBcc: c@d.com", "a@b.com\n", &format!("{}@example.org", "x".repeat(65)),
            &format!("x@{}org", "a.".repeat(127)),
        ] {
            assert!(feedback_payload("Un retour de test.", invalid).is_err());
        }
        for url in [
            "",
            "http://example.com",
            "https://user@example.com",
            "https://example.com/?debug",
        ] {
            assert!(post_feedback(url, payload.clone(), |_, _| panic!("unsafe url")).is_err());
        }
        for code in [202, 302, 307, 429, 503] {
            let result = post_feedback(COMMUNITY_URL, payload.clone(), |request, body| {
                assert_eq!(request.method(), "POST");
                assert_eq!(request.url(), format!("{COMMUNITY_URL}/feedback"));
                assert_eq!(body, payload);
                ureq::Response::new(code, "status", "private diagnostic")
            });
            assert_eq!(result.is_ok(), code == 202);
            assert!(!format!("{result:?}").contains("private"));
        }
        Ok(())
    }
}
