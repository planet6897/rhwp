//! 관계형·고정형 — [#9673] 빈 앵커 자리차지 표 뒤의 다음 빈 앵커 표는 저장 사다리가 증언하는
//! 앞 상자 끝(다음 문단의 첫 줄)에서 시작하고, 그 표의 오프셋은 다음 문단 윗변에서 잰다.
//! 쪽수 검사는 고정형이고 두 표 사이 간격과 상자 안 줄 소속 검사는 관계형이다.
//! 주석 갱신: 2026-12-01 05:40 KST (새 파일)
//!
//! 입력: `samples/issue9673/stacked_anchor_stored_closing.hwp` — 공개 보도자료 「법무부, 외국인
//! 호텔·유흥 분야 종사자 인권보호 강화한다」(HWP 5.0.3.4 저장) 원본 그대로. 구역 0 문단 0 은 오프셋
//! 40HU 의 6×7 자리차지 표 하나를 가진 빈 앵커(뒤 간격 852HU, 저장 줄간격 1052HU), 문단 1 은
//! 앞 간격 200HU·오프셋 2866HU 의 1×1 RowBreak 자리차지 본문 상자를 가진 빈 앵커다. 저장
//! 사다리에서 문단 1 의 첫 줄 vpos 23717 = 0 + 40 + 141 + 23395 + 141(앞 상자 끝)이다.
//! 기준: `pdf/issue9673/stacked_anchor_stored_closing-2020.pdf` — 위 원본의 한/글 2020
//! (11.0.0.9172) Hancom PDF Print, 8쪽.
//!
//! 측정: 2026-12-01(최종 head 재측정), `scripts/visual_sweep.py --silhouette-only`(색상 경계 보정 전 2px 내용 실루엣,
//! raw, 96 DPI), 글꼴 `--font-path ~/Library/Fonts`. 소스는 devel `ab6ed87847` + 이 수정(리베이스 전 `0a9750ae81`·`2a507e9b82`·`0c4d41320c` 위에서도 같은 값).
//! - Native release: 8쪽(한/글 8쪽), 1~8쪽 99.88 / 99.87 / 99.75 / 99.69 / 100.00 / 100.00 /
//!   100.00 / 100.00, 최저 99.69(4쪽).
//! - fresh WASM: 8쪽, 99.96 / 99.97 / 99.96 / 99.71 / 100.00 / 100.00 / 100.00 / 100.00, 최저 99.71(4쪽).
//! - 수정 전 base(`ab6ed87847`, `0a9750ae81` 도 같음) Native: 9쪽(쪽수 불일치), 1쪽 77.55.
//!
//! 증거: `mydocs/pr/assets/issue_9673/{native,wasm,base-native}/stacked_anchor_stored_closing_silhouette.tsv`,
//! 대표 PNG `mydocs/pr/assets/issue_9673/native/{review,overlay}_p001.png`.
//!
//! 좌표 검사는 두 표 사이의 관계와 쪽·상자 안 줄 소속만 본다.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::document_core::DocumentCore;
use rhwp::renderer::render_tree::{BoundingBox, RenderNode, RenderNodeType};

const FIXTURE: &str = "samples/issue9673/stacked_anchor_stored_closing.hwp";
const HANCOM_PAGES: u32 = 8;
const SECTION: usize = 0;
const HEADER_PARA: usize = 0;
const HEADER_CONTROL: usize = 4;
const BOX_PARA: usize = 1;
const BOX_CONTROL: usize = 0;
/// 저장값에서 정한 두 표 사이 간격(HU): 문단 1 윗변(23717 − 앞 간격 200) + 오프셋 2866 +
/// 바깥 위 여백 141 − 앞 표 아래끝(0 + 오프셋 40 + 바깥 위 여백 141 + 높이 23395).
const STORED_GAP_HU: f64 = (23717.0 - 200.0 + 2866.0 + 141.0) - (40.0 + 141.0 + 23395.0);
/// 한/글 저장 칸 사다리가 상자 안에서 쪽을 다시 시작하는 문단의 첫 글.
const FIRST_PAGE_LAST_LINE: &str = "붙임 2, 호텔";
const SECOND_PAGE_FIRST_LINE: &str = "여성가족부, 국가인권위원회";

fn open() -> DocumentCore {
    let bytes = std::fs::read(FIXTURE).expect("fixture");
    DocumentCore::from_bytes(&bytes).expect("문서 로드")
}

fn find<'a>(
    node: &'a RenderNode,
    pred: &dyn Fn(&RenderNode) -> bool,
    out: &mut Vec<&'a RenderNode>,
) {
    if pred(node) {
        out.push(node);
    }
    for child in &node.children {
        find(child, pred, out);
    }
}

fn table_box(root: &RenderNode, para: usize, control: usize) -> Option<BoundingBox> {
    let mut v = Vec::new();
    find(
        root,
        &|n| {
            matches!(&n.node_type, RenderNodeType::Table(t)
                if t.section_index == Some(SECTION)
                    && t.para_index == Some(para)
                    && t.control_index == Some(control)
                    && t.cell_context.is_none())
        },
        &mut v,
    );
    match v.as_slice() {
        [] => None,
        [one] => Some(one.bbox),
        many => panic!("표 ({para},{control}) 가 {}번 그려졌다", many.len()),
    }
}

fn text_of(node: &RenderNode, out: &mut String) {
    if let RenderNodeType::TextRun(run) = &node.node_type {
        out.push_str(run.display_text.as_deref().unwrap_or(&run.text));
    }
    for child in &node.children {
        text_of(child, out);
    }
}

fn page_text(core: &DocumentCore, page: u32) -> String {
    let tree = core.build_page_render_tree(page).unwrap();
    let mut text = String::new();
    text_of(&tree.root, &mut text);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn stacked_empty_anchor_box_starts_at_stored_frame_end() {
    let core = open();
    assert_eq!(
        core.page_count(),
        HANCOM_PAGES,
        "한/글 2020 Print 의 전체 쪽수"
    );

    let tree = core.build_page_render_tree(0).unwrap();
    let header = table_box(&tree.root, HEADER_PARA, HEADER_CONTROL).expect("1쪽 머리 표");
    let body = table_box(&tree.root, BOX_PARA, BOX_CONTROL).expect("1쪽 본문 상자 첫 조각");
    let gap = body.y - (header.y + header.height);
    let expected = STORED_GAP_HU * 96.0 / 7200.0;
    assert!(
        (gap - expected).abs() < 0.5,
        "본문 상자 위끝은 앞 표 아래끝에서 저장 사다리 간격 {expected:.2}px 아래다: {gap:.2}px"
    );
}

#[test]
fn box_lines_follow_stored_cell_page_restarts() {
    let core = open();
    let first = page_text(&core, 0);
    let second = page_text(&core, 1);
    assert!(
        first.contains(FIRST_PAGE_LAST_LINE),
        "상자 첫 조각은 한/글처럼 「{FIRST_PAGE_LAST_LINE}」 줄까지 담는다"
    );
    assert!(
        !second.contains(FIRST_PAGE_LAST_LINE),
        "「{FIRST_PAGE_LAST_LINE}」 줄은 둘째 쪽으로 넘어가지 않는다"
    );
    assert!(
        second.contains(SECOND_PAGE_FIRST_LINE) && !first.contains(SECOND_PAGE_FIRST_LINE),
        "저장 칸 사다리가 다시 시작하는 「{SECOND_PAGE_FIRST_LINE}」 줄은 둘째 쪽에 있다"
    );

    // 상자의 마지막 조각은 셋째 쪽에서 끝나고 넷째 쪽은 「붙임1」 제목 표로 시작한다.
    let fourth = core.build_page_render_tree(3).unwrap();
    assert!(
        table_box(&fourth.root, BOX_PARA, BOX_CONTROL).is_none(),
        "본문 상자는 넷째 쪽으로 넘어가지 않는다"
    );
    assert!(
        table_box(&fourth.root, BOX_PARA + 1, 0).is_some(),
        "넷째 쪽은 다음 문단의 「붙임1」 제목 표로 시작한다"
    );
}
