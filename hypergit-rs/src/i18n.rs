//! Static UI messages only. Never translate Git commands, identifiers, file contents or user data.
//! RustyFiles' existing palette language chooses the locale; unknown codes use English.

pub fn tr<'a>(language: &str, source: &'a str) -> &'a str {
    let language = language.trim().split(['-', '_']).next().unwrap_or_default();
    if !language.eq_ignore_ascii_case("ko") { return source; }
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

}
