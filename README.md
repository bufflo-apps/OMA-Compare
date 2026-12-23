# OMA-Compare

Folder and text file compare for Linux, in the style of Beyond Compare's core screens.
Part of OneMoreApp (OMA). Rust + Tauri.


## v2 (2026-12-23) — common progress status

- Folder compare, text compare and copy planning show the common status window (job, paths, elapsed, indeterminate bar while the total is unknown) with a completion/error notice.
- Copy popup: % + count + current file + elapsed time; a copy failure stays open as an error with a Close button instead of closing quietly.
- Screen and features unchanged from v1. Bottom `omacompare-v3 · v0.3.0`. Build v2 only.
## Features

- Folder compare: left/right tree list, same / different / left-only / right-only colors,
  compare by size+date, size only, or content hash.
- Exclude patterns (default `node_modules, target, .git`; `*.log` wildcards work).
- Text compare: side-by-side line diff (changed / left-only / right-only), double-click
  a file in the folder list to open its diff.
- Copy Left → Right / Right → Left with a confirmation list and progress popup.
  Sync only copies differing or missing files; it never deletes.
- 10 themes, English default / Korean saved. Settings in
  `~/.local/share/omacompare/settings.json`.
- Folder/file picker uses zenity or kdialog when installed; paths can always be typed.

## Build

```bash
./build-appimage.sh --install-deps --install
```

## 한국어

폴더 두 개를 비교해 같음·다름·왼쪽만·오른쪽만을 색으로 보여주고,
텍스트 파일은 줄 단위 차이를 나란히 보여줍니다. 왼쪽→오른쪽 / 오른쪽→왼쪽
복사는 실행 전 목록 확인과 진행 팝업이 있고, 삭제는 하지 않습니다.
