//! [#10136] 관계형·고정형 회귀 — 분할 행 수용 높이, 행 경계에서 나뉜 세로 병합 칸의 정렬,
//! 이어받는 조각의 걸침 부족분 중복.
//!
//! 주석 갱신: 2026-12-10 01:00 KST, 새 파일.
//!
//! 입력: `samples/issue10136/lips_2026_small_business_notice.hwp` — 공개 공고문
//! 「2026년 소상공인 투자연계 지원사업 립스(LIPS) 프로그램 소상공인 모집 공고」(bizinfo, 원본 그대로).
//! - 표 `pi=319`(16×2, RowBreak, 제목행 반복): 행 8 은 19쪽 아래에 모두 들어간다. 행 상자는 칸마다 «그 칸의 글줄 + 그
//!   칸의 안 여백» 중 최댓값이므로 오른쪽 칸 140.3 + 3.8px 가 남은 146.0px 에 들어간다.
//! - 표 `pi=343`(11×3, RowBreak): 칸 (2,1) '가점사항'(rs=2, valign=Center) 저장 줄은 문단 10 에서
//!   vpos 0 으로 되감긴다. 문단 0..9 의 저장 내용 = 12964 + 600 = 13564HU 가 24쪽 프레임이다.
//! - 같은 표 칸 (3,2)(rs=8, 48490HU)은 행 3~10 의 rs=1 선언 합보다 543HU 크다. 25쪽 행 3 은 앞
//!   쪽에서 넘어온 칸 (2,0)/(2,1) 의 남은 내용으로 커지므로 행 10 은 선언 4482HU 를 유지한다.
//!
//! 독립 기준: `pdf/issue10136/lips_2026_small_business_notice-2024.pdf` — 한/글 2024 13.0.0.564
//! Print → Hancom PDF 1.3.0.404, 30쪽.
//! - 96dpi: 24쪽 '가점사항' 칸 첫 글줄 글자 위끝이 행 위 괘선보다 약 20px 아래(rhwp 수정 전 12px).
//!   25쪽 행 3 괘선 120~237px, 행 10 괘선 706~765px(59px).
//!
//! 측정: 2026-12-09, `scripts/visual_sweep.py --silhouette-only --compat 2024 --dpi 96`(4열
//! `silhouette_raw_match_percent`, 색상 경계 보정 전 2px 실루엣), source = 이 파일을 추가한 커밋의
//! 부모 작업트리(base 6907a7264d + 수정), 전체 30쪽 = PDF 30쪽.
//! - Native: 19쪽 100.00, 24쪽 99.99, 25쪽 100.00, 전쪽 최저 97.01(3쪽, #10137 범위).
//! - fresh WASM: 19쪽 99.82, 24쪽 99.92, 25쪽 99.88, 전쪽 최저 96.92(3쪽, #10137 범위).
//! - 수정 전(devel 6907a7264d) Native 31쪽 ≠ PDF 30쪽, 19~30쪽 raw 12.05~84.18.
//! - 증거: `mydocs/pr/assets/issue_10136/` (Native·fresh WASM TSV, 24·25쪽 review·overlay).
//! - 24·25쪽 양쪽 raw 98% 이상·직접 판독 완료라 25쪽 행 10 높이를 선언값 ±2px 로 함께 고정한다.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::document_core::DocumentCore;
use rhwp::model::control::Control;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

const SAMPLE: &str = "samples/issue10136/lips_2026_small_business_notice.hwp";
const HANCOM_PAGES: u32 = 30;

fn core() -> DocumentCore {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(SAMPLE);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    DocumentCore::from_bytes(&bytes).unwrap_or_else(|e| panic!("parse {SAMPLE}: {e:?}"))
}

fn hu(value: f64) -> f64 {
    value / 75.0
}

fn walk<'a>(node: &'a RenderNode, out: &mut Vec<&'a RenderNode>) {
    out.push(node);
    for child in &node.children {
        walk(child, out);
    }
}

/// 쪽 `page` 의 본문 표 `para` 에 속한 칸 노드들.
fn cells(core: &DocumentCore, page: u32, para: usize) -> Vec<(u16, u16, RenderNode)> {
    let tree = core.build_page_render_tree(page).expect("렌더 트리");
    let mut nodes = Vec::new();
    walk(&tree.root, &mut nodes);
    let table = nodes
        .iter()
        .find(|node| {
            matches!(&node.node_type, RenderNodeType::Table(t)
                if t.para_index == Some(para) && t.cell_context.is_none())
        })
        .unwrap_or_else(|| panic!("{}쪽 표 pi={para}", page + 1));
    table
        .children
        .iter()
        .filter_map(|child| match &child.node_type {
            RenderNodeType::TableCell(cell) => Some((cell.row, cell.col, child.clone())),
            _ => None,
        })
        .collect()
}

fn cell(core: &DocumentCore, page: u32, para: usize, row: u16, col: u16) -> RenderNode {
    cells(core, page, para)
        .into_iter()
        .find(|(r, c, _)| (*r, *c) == (row, col))
        .map(|(_, _, node)| node)
        .unwrap_or_else(|| panic!("{}쪽 표 pi={para} 칸 ({row},{col})", page + 1))
}

/// 본문 표 `para` 의 반복 제목행: `repeat_header` 표에서 `is_header` 칸이 덮는 행.
fn repeated_header_rows(core: &DocumentCore, para: usize) -> Vec<u16> {
    let table = core.document().sections[0].paragraphs[para]
        .controls
        .iter()
        .find_map(|control| match control {
            Control::Table(t) => Some(t),
            _ => None,
        })
        .unwrap_or_else(|| panic!("문단 {para} 의 표"));
    if !table.repeat_header {
        return Vec::new();
    }
    let mut rows: Vec<u16> = table
        .cells
        .iter()
        .filter(|cell| cell.is_header)
        .flat_map(|cell| cell.row..cell.row + cell.row_span.max(1))
        .collect();
    rows.sort_unstable();
    rows.dedup();
    rows
}

/// 칸 안 첫 글줄의 위끝.
fn first_line_top(node: &RenderNode) -> f64 {
    let mut nodes = Vec::new();
    walk(node, &mut nodes);
    nodes
        .iter()
        .filter(|n| matches!(n.node_type, RenderNodeType::TextLine(_)))
        .map(|n| n.bbox.y)
        .fold(f64::INFINITY, f64::min)
}

/// 쪽수와 쪽 경계 소유: 한/글 2024 Print 와 같은 30쪽, 표 pi=319 행 8 은 19쪽에 들어가고
/// 20쪽은 반복 제목행과 행 9 부터 이어받는다.
#[test]
fn split_row_is_accepted_on_page_19_and_page_count_matches() {
    let core = core();
    assert_eq!(core.page_count(), HANCOM_PAGES, "한/글 2024 Print 쪽수");
    assert!(
        cells(&core, 18, 319).iter().any(|(row, _, _)| *row == 8),
        "표 pi=319 행 8 은 19쪽에 놓인다"
    );
    // 20쪽은 반복 제목행(한/글 2024 Print 20쪽에도 표시)과 행 8 이후만 이어받는다.
    let header_rows = repeated_header_rows(&core, 319);
    assert!(
        header_rows.iter().all(|row| *row < 8),
        "제목행은 행 8 앞에 있다: {header_rows:?}"
    );
    let page_20_rows: Vec<u16> = cells(&core, 19, 319)
        .iter()
        .map(|(row, _, _)| *row)
        .collect();
    assert!(
        page_20_rows
            .iter()
            .all(|row| *row >= 8 || header_rows.contains(row)),
        "20쪽은 제목행 {header_rows:?} 과 행 8 이후만 이어받는다: {page_20_rows:?}"
    );
    assert!(
        !page_20_rows.contains(&8) && page_20_rows.contains(&9),
        "행 8 은 19쪽에 모두 들어가고 20쪽은 행 9 부터 이어진다: {page_20_rows:?}"
    );
}

/// 24쪽 '가점사항' 칸: 저장 프레임(문단 0..9 = 13564HU)이 조각 상자 안에서 가운데 정렬된다.
/// 기대 위치는 원본 저장값(안 여백 283HU, 저장 프레임 내용)과 조각 상자 높이로만 계산한다.
#[test]
fn row_boundary_split_span_centers_its_stored_page_frame() {
    let core = core();
    let node = cell(&core, 23, 343, 2, 1);
    let pad = hu(283.0);
    let inner = node.bbox.height - 2.0 * pad;
    let expected = node.bbox.y + pad + (inner - hu(13564.0)).max(0.0) / 2.0;
    let top = first_line_top(&node);
    assert!(
        (top - expected).abs() <= 1.0,
        "첫 글줄 위끝 {top:.2} ≠ 가운데 정렬 {expected:.2} (칸 위 {:.2}, 높이 {:.2})",
        node.bbox.y,
        node.bbox.height
    );
    assert!(
        top > node.bbox.y + pad + 4.0,
        "Top 강제(칸 위 + 여백)가 아니다"
    );
}

/// 25쪽: 행 3 이 넘어온 내용으로 커졌으므로 행 3~10 칸은 행 10 에 부족분을 다시 더하지 않는다.
#[test]
fn continuation_does_not_repeat_span_deficit_on_last_row() {
    let core = core();
    let last = cell(&core, 24, 343, 10, 1);
    let span = cell(&core, 24, 343, 3, 2);
    // 관계: 걸침 칸은 선언 높이를 지키고, 끝 행은 같은 바닥에서 닫힌다.
    assert!(
        span.bbox.height + 1.0 >= hu(48490.0),
        "행 3~10 칸 높이 {:.2} < 선언 {:.2}",
        span.bbox.height,
        hu(48490.0)
    );
    let span_bottom = span.bbox.y + span.bbox.height;
    let last_bottom = last.bbox.y + last.bbox.height;
    assert!(
        (span_bottom - last_bottom).abs() <= 1.0,
        "걸침 칸과 행 10 바닥"
    );
    // 고정: 25쪽 양쪽 raw 98% 이상·직접 판독 완료 — 행 10 은 rs=1 선언 4482HU(59.76px) ±2px.
    assert!(
        (last.bbox.height - hu(4482.0)).abs() <= 2.0,
        "행 10 높이 {:.2}, 선언 {:.2}(PDF 59px)",
        last.bbox.height,
        hu(4482.0)
    );
}
