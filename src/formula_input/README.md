# 수식 숫자 입력 컴포넌트

`formula_input` 디렉터리를 다른 eframe 프로젝트의 `src` 아래에 두고 앱 루트에서 모듈을 선언합니다. 이 프로젝트에서 확인한 eframe 버전은 0.36.2입니다. 수식 계산만 필요하면 표준 라이브러리만 사용하는 `expression.rs`를 독립적으로 쓸 수 있습니다.

```rust
mod formula_input;
use formula_input::Number;

fn controls(ui: &mut eframe::egui::Ui, bpm: &mut f64, level: &mut f32) {
    ui.add(Number::new(bpm).range(10.0..=999.0).suffix(" BPM"));
    ui.add(Number::slider(level, 0.0..=2.0).text("음량"));
}
```

키보드 편집 중에는 실제 값을 바꾸지 않습니다. Enter나 포커스 이동으로 정상적인 식을 확정해서 값이 바뀐 경우와 드래그로 값이 바뀐 경우에 `Response::changed()`가 참입니다. 정수형은 반올림하고 범위에 맞춥니다. 수식은 유한한 `f64`로 계산하므로 큰 정수의 정확한 식별자나 고정 소수점 회계에는 적합하지 않습니다.

- `expression::evaluate("0x10 / (2 + 2)=")`는 `Ok(4.0)`을 반환합니다. `expression::value_only`로 등호 지시 여부를 구분합니다. 실패 시 `Error::span`은 원본 UTF-8 문자열의 바이트 범위입니다.
- 자동으로 설정한 값에는 `.derived(format!("{frames} * 1000 / {rate}"), 1000.0 / rate as f64)`처럼 근거와 저장 단위 한 칸의 크기를 붙입니다. 정확히 일치해야 한다면 두 번째 인자를 `0.0`으로 지정합니다. 사용자가 확정한 식이 우선하며 양 끝의 등호는 자동 생성식도 숨깁니다.
- 편집 대상이 달라지는 위치에는 `.id_salt((track_id, note_id))`처럼 식별자를 지정합니다. 같은 숫자로 강제 초기화할 때도 구분해야 한다면 초기화 횟수를 키에 포함합니다. 값 자체가 달라지면 이전 식은 자동으로 무효가 됩니다.
- 식은 egui의 임시 메모리에만 보관합니다. 문서 교체 시 `formula_input::clear(ui.ctx())`를 호출하면 해당 컨텍스트의 식과 미완성 입력을 일괄 초기화합니다.
