//! Static UI messages only. Never translate Git commands, identifiers, file contents or user data.
//! RustyFiles' existing palette language chooses the locale; unknown codes use English.

pub fn is_korean(language: &str) -> bool {
    language.trim().split(['-', '_']).next().unwrap_or_default().eq_ignore_ascii_case("ko")
}

pub fn tr<'a>(language: &str, source: &'a str) -> &'a str {
    if !is_korean(language) { return source; }
    match source {
        "Accent" => "강조 색",
        "Accounts" => "계정",
        "All" => "전체",
        "Amend" => "커밋 수정",
        "Animation Feel" => "애니메이션 느낌",
        "Appearance & Themes" => "모양 및 테마",
        "Archive Plaintext" => "평문 자격 증명 보관",
        "Auto RF" => "RF 자동",
        "Auto-hide edge capsule" => "가장자리 캡슐 자동 숨기기",
        "Auto-set upstream on first push" => "첫 푸시 시 업스트림 자동 설정",
        "BRANCH" => "브랜치",
        "Behavior" => "동작",
        "Bind" => "연결",
        "Border" => "테두리",
        "CHANGES" => "변경 사항",
        "CUSTOM" => "사용자 지정",
        "Cancel" => "취소",
        "Card" => "카드",
        "Changes" => "변경 사항",
        "Check URL" => "URL 확인",
        "Close" => "닫기",
        "Commit" => "커밋",
        "Commit Identity" => "커밋 작성자 정보",
        "Commit message (Ctrl+Enter)" => "커밋 메시지(Ctrl+Enter)",
        "Confirm" => "확인",
        "Confirm before discarding" => "변경 사항을 버리기 전 확인",
        "Connected · forwarding badge & notifications" => "연결됨 · 배지 및 알림 전달 중",
        "Create" => "만들기",
        "Create an empty remote repository" => "빈 원격 저장소 만들기",
        "Custom Theme Studio" => "사용자 지정 테마 스튜디오",
        "DEFAULT" => "기본값",
        "Dark" => "어둡게",
        "Dark only in OLED" => "OLED는 어두운 모드만 지원",
        "Default" => "기본값",
        "Diff" => "변경 내용",
        "Drop" => "삭제",
        "Dynamic Island" => "다이내믹 아일랜드",
        "EXISTING GIT" => "기존 Git 저장소",
        "Exists" => "이미 존재함",
        "Exists · won't overwrite" => "이미 존재함 · 덮어쓰지 않음",
        "Float" => "띄우기",
        "Folder" => "폴더",
        "Follow active RustyFiles folder" => "활성 RustyFiles 폴더 따라가기",
        "Following rustyfiles look.json. Turn off Sync with RustyFiles to override locally." => "rustyfiles의 look.json을 따르고 있습니다. 별도로 설정하려면 RustyFiles와 동기화를 끄세요.",
        "Git is using credential.helper=store instead of Windows Credential Manager, which can break GitHub logins or re-prompt." => "Git이 Windows 자격 증명 관리자 대신 credential.helper=store를 사용 중입니다. GitHub 로그인이 실패하거나 다시 인증해야 할 수 있습니다.",
        "GitHub Accounts" => "GitHub 계정",
        "GitHub username" => "GitHub 사용자 이름",
        "Glass Opacity" => "유리 불투명도",
        "Guided Publish / Link to GitHub" => "GitHub 게시 및 연결 안내",
        "HAS ORIGIN" => "원격 origin 연결됨",
        "Harmonize" => "색상 조화",
        "Hide completely (no edge line)" => "완전히 숨기기(가장자리 선 없음)",
        "History" => "기록",
        "Hold Diff to preview & scroll · Undo reverts just that file." => "Diff를 길게 눌러 미리 보고 스크롤 · 실행 취소는 해당 파일만 되돌립니다.",
        "INITIAL COMMIT MESSAGE" => "초기 커밋 메시지",
        "ISLAND POSITION" => "아일랜드 위치",
        "Init Local" => "로컬 초기화",
        "Initial commit" => "초기 커밋",
        "Initializing, committing & pushing…" => "초기화, 커밋 및 푸시 중…",
        "Input" => "입력",
        "Input field" => "입력란",
        "Invisible when tucked — hover edge or Ctrl+Alt+G" => "숨겨진 동안 보이지 않음 · 가장자리에 마우스를 올리거나 Ctrl+Alt+G",
        "Launch at Windows sign-in" => "Windows 로그인 시 실행",
        "Leave README, .gitignore, and License unchecked on GitHub so HyperGit can push cleanly with zero merge conflicts." => "HyperGit이 병합 충돌 없이 푸시할 수 있도록 GitHub에서 README, .gitignore 및 라이선스 추가 옵션을 선택하지 마세요.",
        "Left" => "왼쪽",
        "Light" => "밝게",
        "Link & Push" => "연결 및 푸시",
        "Link GitHub Account (Browser)" => "GitHub 계정 연결(브라우저)",
        "Link GitHub →" => "GitHub 연결 →",
        "Live 6-Token Preview" => "6개 디자인 토큰 실시간 미리 보기",
        "Loading diff preview…" => "변경 내용 미리 보기 불러오는 중…",
        "Loading repository…" => "저장소 불러오는 중…",
        "Local repo · Not published yet" => "로컬 저장소 · 아직 게시되지 않음",
        "MERGE CONFLICTS" => "병합 충돌",
        "MIT LICENSE" => "MIT 라이선스",
        "MODE" => "모드",
        "MacBook-style #000 pill, no edges, indicators only" => "MacBook 스타일의 #000 캡슐, 테두리 없이 표시기만 표시",
        "Match RustyFiles UI font" => "RustyFiles UI 글꼴과 일치",
        "Mirror RustyFiles mode, theme pack & accent" => "RustyFiles의 모드, 테마 팩 및 강조 색을 따릅니다",
        "NEW REPO" => "새 저장소",
        "New" => "새로 만들기",
        "New branch name…" => "새 브랜치 이름…",
        "No Git repository here" => "여기에 Git 저장소가 없습니다",
        "No GitHub accounts linked in vault yet." => "보안 저장소에 연결된 GitHub 계정이 없습니다.",
        "No commits yet." => "아직 커밋이 없습니다.",
        "No diff content." => "표시할 변경 내용이 없습니다.",
        "No file changes recorded." => "기록된 파일 변경 사항이 없습니다.",
        "No matching repositories" => "일치하는 저장소가 없습니다",
        "No origin remote configured" => "origin 원격 저장소가 설정되지 않았습니다",
        "No stashes saved." => "저장된 스태시가 없습니다.",
        "Non-destructive: existing files are never overwritten." => "기존 파일을 덮어쓰지 않습니다.",
        "Open" => "열기",
        "Open Folder" => "폴더 열기",
        "Open GitHub New Repo" => "GitHub 새 저장소 만들기 열기",
        "Open a folder in RustyFiles" => "RustyFiles에서 폴더를 여세요",
        "Optional stash label…" => "스태시 이름(선택)…",
        "Or save a Personal Access Token directly into Vault" => "또는 개인 액세스 토큰을 보안 저장소에 직접 저장하세요.",
        "PIN" => "고정",
        "Paste the repository URL" => "저장소 URL 붙여넣기",
        "Plaintext credential store detected" => "평문 자격 증명 저장소가 감지됨",
        "Pop" => "가져오기",
        "Pre-flight safety heads-up" => "작업 전 안전 안내",
        "Preparing diff…" => "변경 내용 준비 중…",
        "Publish" => "게시",
        "Publish to GitHub" => "GitHub에 게시",
        "Publishing…" => "게시 중…",
        "Pull" => "풀",
        "Pure black notch island" => "순수 검정 노치 아일랜드",
        "Push" => "푸시",
        "Quit HyperGit" => "HyperGit 종료",
        "RECENTLY VISITED IN RUSTYFILES" => "RUSTYFILES에서 최근 방문",
        "RUSTYFILES PACKS" => "RUSTYFILES 테마 팩",
        "Ready · auto-connects when dcIslands runs" => "준비됨 · dcIslands 실행 시 자동으로 연결",
        "Recent Commits" => "최근 커밋",
        "Reduced" => "동작 줄이기",
        "Refraction Sheen" => "굴절 광택",
        "Refresh" => "새로 고침",
        "Remote Connection" => "원격 연결",
        "Repo essentials & safety check" => "저장소 기본 파일 및 안전 점검",
        "Repositories" => "저장소",
        "Revert" => "되돌리기",
        "Right" => "오른쪽",
        "RustyFiles not detected — using standalone themes" => "RustyFiles를 찾지 못해 독립 테마를 사용합니다",
        "STAGED CHANGES" => "스테이징된 변경 사항",
        "SURFACE STYLE" => "표면 스타일",
        "Save" => "저장",
        "Save & Apply" => "저장 및 적용",
        "Save Global" => "전역 설정 저장",
        "Save This Repo" => "이 저장소에 저장",
        "Save Token to Vault" => "보안 저장소에 토큰 저장",
        "Scanning…" => "검사 중…",
        "Scroll wheel to inspect · Release mouse to close" => "휠로 스크롤하여 확인 · 마우스 버튼을 놓으면 닫힘",
        "Search repos, paths, groups…" => "저장소, 경로, 그룹 검색…",
        "Settings" => "설정",
        "Show fewer" => "간략히 표시",
        "Show untracked files" => "추적되지 않은 파일 표시",
        "Sign in once via browser OAuth—tokens stay encrypted in Windows Credential Manager across Git, VS Code & RustyFiles." => "브라우저 OAuth로 한 번 로그인하면 Git, VS Code 및 RustyFiles에서 토큰이 Windows 자격 증명 관리자에 암호화되어 보관됩니다.",
        "Sign in via HyperGit's Accounts tab (browser OAuth) and try again." => "HyperGit의 계정 탭에서 브라우저 OAuth로 로그인한 후 다시 시도하세요.",
        "Snappy" => "빠르게",
        "Stage" => "스테이징",
        "Starter .gitignore" => "기본 .gitignore",
        "Starter README.md" => "기본 README.md",
        "Stash" => "스태시",
        "Switch SSH → HTTPS (Credential Manager)" => "SSH에서 HTTPS로 전환(자격 증명 관리자)",
        "Sync with RustyFiles" => "RustyFiles와 동기화",
        "Sync with dcIslands Hub" => "dcIslands Hub와 동기화",
        "THEMES" => "테마",
        "THIS REPO" => "이 저장소",
        "Test Auth" => "인증 테스트",
        "Test SSH" => "SSH 테스트",
        "Text" => "텍스트",
        "Theme name (e.g. Ocean Dusk)" => "테마 이름(예: Ocean Dusk)",
        "Tip: Starter .gitignore automatically excludes .env, *.pem, and *.key files." => "팁: 기본 .gitignore는 .env, *.pem, *.key 파일을 자동으로 제외합니다.",
        "Tip: drag the pill/circle or header grip anywhere to snap or float." => "팁: 캡슐·원형 또는 헤더 손잡이를 끌어 화면 가장자리에 고정하거나 띄울 수 있습니다.",
        "Top" => "위쪽",
        "Tuck Right/Left/Top pill until cursor hits edge" => "커서가 가장자리에 닿을 때까지 오른쪽·왼쪽·위쪽 캡슐 숨기기",
        "UNTRACKED" => "추적되지 않은 파일",
        "Undo Last" => "마지막 작업 실행 취소",
        "Undo last commit" => "마지막 커밋 실행 취소",
        "Unstage" => "스테이징 해제",
        "Updates are managed by rustyfiles (Settings › Add-ons). Toggle anytime with Ctrl+Alt+G." => "업데이트는 rustyfiles에서 관리합니다(설정 › 추가 기능). Ctrl+Alt+G로 언제든 전환할 수 있습니다.",
        "Use RustyFiles' configured font family" => "RustyFiles에 설정된 글꼴 사용",
        "Use Secure Vault" => "보안 저장소 사용",
        "VISUAL COLOR PICKER" => "시각적 색상 선택기",
        "Valid URL" => "유효한 URL",
        "Window" => "창",
        "Working tree clean" => "작업 트리에 변경 사항 없음",
        "ghp_… (encrypted vault)" => "ghp_… (암호화 저장소)",
        "★ Starred" => "★ 즐겨찾기",
        "STAGED" => "스테이징됨",
        "NEW" => "새 파일",
        "CONFLICT" => "충돌",
        "UNSTAGED" => "스테이징되지 않음",
        "{} in progress — resolve conflicts first." => "{} 진행 중 — 먼저 충돌을 해결하세요.",
        "Stashes ({})" => "스태시({})",
        "{} FILE" => "파일 {}개",
        "{} FILES" => "파일 {}개",
        "Show all {} files" => "파일 {}개 모두 표시",
        "Detected: {} · {} files" => "감지됨: {} · 파일 {}개",
        "Auto ({})" => "자동({})",
        "{} lines" => "{}줄",
        "Docked to right edge" => "오른쪽 가장자리에 고정됨",
        "Docked to left edge" => "왼쪽 가장자리에 고정됨",
        "Docked to top Dynamic Island" => "위쪽 다이내믹 아일랜드에 고정됨",
        "Floating circle mode" => "떠 있는 원형 모드",
        "Drag the pill anytime to reposition." => "캡슐을 끌어 언제든 위치를 바꿀 수 있습니다.",
        "Shipped to {}!" => "{}에 푸시했습니다!",
        "All commits are live on remote." => "모든 커밋이 원격 저장소에 반영되었습니다.",
        "Message needed" => "메시지가 필요함",
        "Write a quick commit summary first." => "먼저 커밋 요약을 입력하세요.",
        "Commit failed" => "커밋 실패",
        "1 file" => "파일 1개",
        "{} files" => "파일 {}개",
        "Tree spotless · {} live on {}" => "작업 트리에 변경 없음 · {}이(가) {}에 반영됨",
        "{} pushed · \"{}\"" => "{} 푸시됨 · \"{}\"",
        "Committed — push failed" => "커밋 완료 — 푸시 실패",
        "Amended cleanly · Nice session." => "커밋 수정 완료 · 작업 트리에 변경 없음",
        "{} saved · Clean working tree!" => "{} 저장됨 · 작업 트리에 변경 없음!",
        "Tree spotless!" => "작업 트리에 변경 사항 없음!",
        "Commit amended!" => "커밋이 수정되었습니다!",
        "Committed!" => "커밋되었습니다!",
        "Published to Remote!" => "원격 저장소에 게시되었습니다!",
        "Folder linked, committed & pushed upstream." => "폴더를 연결하고 커밋하여 업스트림에 푸시했습니다.",
        "Open a valid folder first." => "먼저 유효한 폴더를 여세요.",
        "Opened {} in browser" => "브라우저에서 {} 열림",
        "Could not launch default browser." => "기본 브라우저를 실행할 수 없습니다.",
        "No remote web URL" => "원격 웹 URL 없음",
        "Add a GitHub/GitLab/Bitbucket origin remote first." => "먼저 GitHub, GitLab 또는 Bitbucket의 origin 원격 저장소를 추가하세요.",
        "Discard ALL unstaged & untracked changes?" => "스테이징되지 않은 변경 사항과 추적되지 않은 파일을 모두 버리시겠습니까?",
        "Discard {}?" => "{}의 변경 사항을 버리시겠습니까?",
        "Undo last commit? (Changes stay staged)" => "마지막 커밋을 실행 취소하시겠습니까? (변경 사항은 스테이징된 상태로 유지됩니다)",
        "Drop {}?" => "스태시 {}을(를) 삭제하시겠습니까?",
        "Revert entire commit {}?" => "커밋 {} 전체를 되돌리시겠습니까?",
        "Revert {} from {}?" => "파일 {}의 변경을 커밋 {} 기준으로 되돌리시겠습니까?",
        "Back up & remove plaintext ~/.git-credentials?" => "평문 ~/.git-credentials를 백업하고 제거하시겠습니까?",
        "Unlink @{} from vault?" => "보안 저장소에서 @{} 계정 연결을 해제하시겠습니까?",
        "Complete sign-in in your browser…" => "브라우저에서 로그인을 완료하세요…",
        "Deleted custom theme" => "사용자 지정 테마를 삭제했습니다",
        "Refreshed themes" => "테마를 새로 고쳤습니다",
        "Pure black notch enabled" => "순수 검정 노치를 사용합니다",
        "Themed island restored" => "테마가 적용된 아일랜드를 복원했습니다",
        "Hover or collapse to see the edge pill." => "가장자리 캡슐을 보려면 마우스를 올리거나 창을 접으세요.",
        "OLED is dark-only" => "OLED는 어두운 모드만 지원합니다",
        "Switch to HyperGlass, Liquid, Obsidian, or Solid for Light mode." => "밝은 모드를 사용하려면 HyperGlass, Liquid, Obsidian 또는 Solid로 전환하세요.",
        "Custom theme saved!" => "사용자 지정 테마가 저장되었습니다!",
        "6-token theme saved to %APPDATA%\\hypergit\\themes" => "6개 디자인 토큰 테마를 %APPDATA%\\hypergit\\themes에 저장했습니다",
        "Motion set to {}" => "애니메이션을 {}(으)로 설정했습니다",
        "Auto-hide enabled" => "자동 숨기기 켜짐",
        "Auto-hide disabled" => "자동 숨기기 꺼짐",
        "Completely hidden — hover screen edge or Ctrl+Alt+G." => "완전히 숨겨졌습니다. 화면 가장자리에 마우스를 올리거나 Ctrl+Alt+G를 누르세요.",
        "Touch the docked edge to peek & expand." => "고정된 가장자리에 마우스를 올려 미리 보고 펼칠 수 있습니다.",
        "Completely hidden when tucked" => "숨겨지면 완전히 보이지 않음",
        "Thin edge line restored" => "가는 가장자리 선을 복원했습니다",
        "Zero visible pixels — hover docked edge or press Ctrl+Alt+G." => "보이는 픽셀이 없습니다. 고정된 가장자리에 마우스를 올리거나 Ctrl+Alt+G를 누르세요.",
        "Shows a subtle edge sliver while auto-hidden." => "자동으로 숨겨졌을 때 가는 가장자리 선을 표시합니다.",
        "Auto-start enabled" => "자동 시작 켜짐",
        "Auto-start disabled" => "자동 시작 꺼짐",
        "Opened terminal" => "터미널 열림",
        "Sidebar pinned open" => "사이드바 열린 상태로 고정됨",
        "Auto-collapse enabled" => "자동 접기 켜짐",
        "Tracking active RustyFiles folder" => "활성 RustyFiles 폴더를 따라가는 중",
        "Starred repository" => "저장소를 즐겨찾기에 추가했습니다",
        "Unstarred repository" => "저장소를 즐겨찾기에서 제거했습니다",
        "Operation failed" => "작업 실패",
        "Operation completed" => "작업 완료",
        "Publish failed" => "게시 실패",
        "Paste a valid Git remote URL (https://…, git@…, ssh://…) or local bare repo path." => "유효한 Git 원격 URL(https://…, git@…, ssh://…) 또는 로컬 베어 저장소 경로를 붙여넣으세요.",
        "Synced · {} · {}" => "동기화됨 · {} · {}",
        "Standalone · {} · {}" => "독립 테마 · {} · {}",
        "Custom · {} · {}" => "사용자 지정 · {} · {}",
        "Tracking RustyFiles…" => "RustyFiles 폴더 추적 중…",
        "+ Tag" => "+ 태그",
        "helper: {}" => "도우미: {}",
        "none" => "없음",
        "Auto" => "자동",
        "General" => "일반",
        "None" => "없음",
        "TOP · CENTER" => "상단 · 중앙",
        "TOP EDGE" => "상단 가장자리",
        "ORB" => "원형",
        _ => source,
    }
}

/// Insert positional values into a translated UI template; argument text is never reinterpreted.
pub fn format(language: &str, template: &str, arguments: &[&str]) -> String {
    let translated = tr(language, template);
    let translated = if translated.matches("{}").count() == arguments.len() { translated } else { template };
    let mut pieces = translated.split("{}");
    let mut result = pieces.next().unwrap_or_default().to_string();
    for (index, piece) in pieces.enumerate() {
        result.push_str(arguments.get(index).copied().unwrap_or("{}"));
        result.push_str(piece);
    }
    result
}

/// Keep already-translated interface messages separate from raw operation diagnostics.
pub enum ToastMessage {
    Ui(String),
    Diagnostic(String),
}

pub fn toast_message(language: &str, ok: bool, message: ToastMessage) -> (String, String) {
    match message {
        ToastMessage::Ui(title) => (title, String::new()),
        ToastMessage::Diagnostic(diagnostic) => result_message(language, ok, diagnostic),
    }
}

/// Korean summary with the original backend message kept byte-for-byte as detail.
/// For other locales, retain the pre-localization title and empty detail.
pub fn result_message(language: &str, ok: bool, diagnostic: String) -> (String, String) {
    if is_korean(language) {
        (tr(language, if ok { "Operation completed" } else { "Operation failed" }).to_string(), diagnostic)
    } else {
        (diagnostic, String::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn korean_uses_the_catalog_and_unknown_languages_preserve_english() {
        for code in ["ko", "ko-KR", "KO_kr"] {
            assert_eq!(tr(code, "Settings"), "설정");
            assert_eq!(tr(code, "Publish to GitHub"), "GitHub에 게시");
            assert_eq!(tr(code, "Commit message (Ctrl+Enter)"), "커밋 메시지(Ctrl+Enter)");
        }
        for code in ["en", "es-ES", "fr", "system", ""] {
            assert_eq!(tr(code, "Settings"), "Settings");
        }
        assert_eq!(tr("ko", "feature/name"), "feature/name");
    }
    #[test]
    fn formatting_preserves_values_and_uses_english_fallback() {
        assert_eq!(format("ko-KR", "Stashes ({})", &["3"]), "스태시(3)");
        assert_eq!(format("en", "{} lines", &["3"]), "3 lines");
        assert_eq!(format("ko", "Detected: {} · {} files", &["name{}", "6"]), "감지됨: name{} · 파일 6개");
    }

    #[test]
    fn toast_distinguishes_ui_messages_from_raw_diagnostics() {
        for source in ["Open a valid folder first.", "Could not launch default browser."] {
            let title = tr("ko-KR", source).to_string();
            assert_eq!(
                toast_message("ko-KR", false, ToastMessage::Ui(title.clone())),
                (title, String::new())
            );
            assert_eq!(
                toast_message("en", false, ToastMessage::Ui(source.to_string())),
                (source.to_string(), String::new())
            );
        }
        let diagnostic = r"fatal: C:\repo\file{}: permission denied".to_string();
        assert_eq!(
            toast_message("ko-KR", false, ToastMessage::Diagnostic(diagnostic.clone())),
            ("작업 실패".to_string(), diagnostic.clone())
        );
        assert_eq!(
            toast_message("en", false, ToastMessage::Diagnostic(diagnostic.clone())),
            (diagnostic, String::new())
        );
    }

    #[test]
    fn custom_theme_saved_toast_preserves_windows_path() {
        let source = r"6-token theme saved to %APPDATA%\hypergit\themes";
        assert_eq!(tr("en", source), source);
        assert_eq!(tr("ko-KR", source), r"6개 디자인 토큰 테마를 %APPDATA%\hypergit\themes에 저장했습니다");
        assert!(!tr("ko-KR", source).contains('\t'));
    }

    #[test]
    fn result_summary_preserves_the_raw_diagnostic() {
        let raw = r"fatal: C:\repo\file{}: permission denied".to_string();
        assert_eq!(result_message("ko-KR", false, raw.clone()), ("작업 실패".to_string(), raw.clone()));
        assert_eq!(result_message("ko", true, raw.clone()), ("작업 완료".to_string(), raw.clone()));
        assert_eq!(result_message("en", false, raw.clone()), (raw, String::new()));
        assert_eq!(format("ko", "Discard {}?", &["file{2}.rs"]), "file{2}.rs의 변경 사항을 버리시겠습니까?");
    }

}
