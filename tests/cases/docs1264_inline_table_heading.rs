//! 고정형·관계형 조판 회귀. 제목 줄 안에 든 표와 뒤 글이 같은 줄에 놓이고, 그 줄을 한 번만 전진하는지
//! 검사한다.
//! 주석 갱신 2026-12-25 17:25 KST. 쪽수는 한글 2020 인쇄본이고, 다음 문단까지의 거리는 원본 저장 줄의
//! 위치 차이다. 절대 화면 좌표는 고정하지 않는다.
//! 측정 2026-12-25, 96 DPI, 색상 경계 보정 전 2px 실루엣(`silhouette_raw_match_percent`), 한글 2020
//! Print PDF `pdf/docs1264/457296-2020.pdf`와 전체 21쪽 대조(Native / fresh WASM):
//! - 4쪽 99.40% / 99.26%
//! - 5쪽 99.72% / 99.66%
//! - 9쪽 99.28% / 99.08%
//! - 10쪽 99.41% / 99.27%
//! - 전쪽 최저 99.16% / 96.59%
//!
//! 증거는 `mydocs/pr/assets/docs1264/`에 있다.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::renderer::render_tree::{BoundingBox, RenderNode, RenderNodeType};
use rhwp::DocumentCore;

/// 제목 문단 번호와 한글 2020 인쇄본의 쪽(1부터).
const HEADINGS: [(usize, u32); 6] = [(53, 4), (63, 4), (70, 5), (80, 5), (184, 9), (212, 10)];

fn open() -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read("samples/docs1264/457296.hwpx").unwrap()).unwrap()
}

/// 본문 문단의 글줄과 표를 모은다. 표 안의 문단은 번호를 따로 쓰므로 내려가지 않는다.
fn collect(
    node: &RenderNode,
    lines: &mut Vec<(usize, BoundingBox)>,
    tables: &mut Vec<(usize, BoundingBox)>,
) {
    match &node.node_type {
        RenderNodeType::TextLine(line) => {
            lines.extend(line.para_index.map(|para| (para, node.bbox)));
        }
        RenderNodeType::Table(table) => {
            tables.extend(table.para_index.map(|para| (para, node.bbox)));
            return;
        }
        _ => {}
    }
    for child in &node.children {
        collect(child, lines, tables);
    }
}

fn check_headings(core: &DocumentCore, source: &str) {
    assert_eq!(core.page_count(), 21, "{source}");
    let paragraphs = &core.document().sections[0].paragraphs;
    for (heading, page) in HEADINGS {
        let (mut lines, mut tables) = (Vec::new(), Vec::new());
        let tree = core.build_page_render_tree(page - 1).unwrap();
        collect(&tree.root, &mut lines, &mut tables);
        let of = |items: &[(usize, BoundingBox)], para: usize| -> Vec<BoundingBox> {
            items
                .iter()
                .filter(|item| item.0 == para)
                .map(|item| item.1)
                .collect()
        };
        let (line, table) = (of(&lines, heading), of(&tables, heading));
        let ([line], [table]) = (line.as_slice(), table.as_slice()) else {
            panic!(
                "{source} 문단 {heading}: 글줄 {}, 표 {}",
                line.len(),
                table.len()
            );
        };
        // 표 높이가 줄 높이와 같으므로 위아래가 모두 맞아야 한 줄이다.
        assert!(
            (line.y - table.y).abs() < 1.0 && (line.height - table.height).abs() < 1.0,
            "{source} 문단 {heading}: 글줄 {line:?}, 표 {table:?}"
        );
        // 다음 문단은 저장된 줄 위치의 차이만큼 아래에서 시작한다.
        let next = of(&lines, heading + 1);
        let stored = |para: usize| paragraphs[para].line_segs[0].vertical_pos;
        let expected = f64::from(stored(heading + 1) - stored(heading)) / 75.0;
        let actual = next.first().expect("다음 문단").y - line.y;
        assert!(
            (actual - expected).abs() < 1.0,
            "{source} 문단 {heading}: 다음 문단까지 {actual}, 저장값 {expected}"
        );
    }
}

/// 한글이 제목 번호·표·제목 글을 한 줄로 저장했다. 표에 `flowWithText=0`이 적혀 있어도 그 줄은
/// 한 번만 전진한다.
#[test]
fn docs1264_heading_text_stays_beside_its_inline_table() {
    let core = open();
    for (heading, _) in HEADINGS {
        let para = &core.document().sections[0].paragraphs[heading];
        assert_eq!(para.line_segs.len(), 1, "{heading}");
        assert!(
            matches!(para.controls.as_slice(), [Control::Table(table)]
                if table.common.treat_as_char && !table.common.flow_with_text),
            "{heading}"
        );
    }
    check_headings(&core, "원본");
}

/// HWPX와 HWP로 저장한 뒤 다시 열어도 같다.
#[test]
fn docs1264_heading_lines_survive_saving() {
    let core = open();
    let hwpx = core.export_hwpx_native().unwrap();
    check_headings(&DocumentCore::from_bytes(&hwpx).unwrap(), "HWPX");
    let hwp = core.export_hwp_with_adapter_snapshot().unwrap();
    check_headings(&DocumentCore::from_bytes(&hwp).unwrap(), "HWP");
}
