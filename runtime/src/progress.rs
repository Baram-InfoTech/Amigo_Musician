//! 진행률은 작업을 실행하는 스레드에서만 보고한다. 다른 곡의 선행 로딩과 섞지 않는다.
use std::cell::RefCell;

struct Listener {
    last: Option<u8>,
    send: Box<dyn FnMut(u8)>,
}

thread_local! {
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
}

/// 호출 범위 안에서만 알림을 받는다. 오류나 패닉으로 끝나도 이전 관찰자를 복원한다.
pub fn observe<T>(send: impl FnMut(u8) + 'static, work: impl FnOnce() -> T) -> T {
    struct Restore(Option<Listener>);
    impl Drop for Restore {
        fn drop(&mut self) {
            LISTENER.set(self.0.take());
        }
    }
    let _restore = Restore(LISTENER.replace(Some(Listener {
        send: Box::new(send),
        last: None,
    })));
    work()
}

pub fn percent(done: u64, total: u64) -> Option<u8> {
    (total > 0).then(|| (u128::from(done.min(total)) * 100 / u128::from(total)) as u8)
}

/// 같은 정수 백분율을 매 오디오 블록마다 UI나 JNI로 다시 보내지 않는다.
pub fn report(done: u64, total: u64) {
    LISTENER.with_borrow_mut(|listener| {
        if let Some(listener) = listener
            && let Some(value) = percent(done, total)
            && listener.last != Some(value)
        {
            listener.last = Some(value);
            (listener.send)(value);
        }
    });
}

/// 여러 파일이나 프리셋을 처리하는 중에는 개별 디코더가 전체 진행률을 덮지 않는다.
pub fn unmeasured() -> bool {
    LISTENER.with_borrow(|slot| {
        slot.as_ref()
            .is_some_and(|listener| listener.last.is_none())
    })
}

/// 현재 항목을 시작하기 전에 완료된 항목 수만 센다.
pub fn items<I: ExactSizeIterator>(iter: I) -> impl Iterator<Item = I::Item> {
    let total = iter.len() as u64;
    iter.enumerate().map(move |(i, item)| {
        if total > 1 {
            report(i as u64, total);
        }
        item
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[test]
    fn work_is_scoped_and_unknown_totals_have_no_percentage() {
        assert_eq!(percent(1, 0), None);
        assert_eq!(percent(u64::MAX - 1, u64::MAX), Some(99));
        assert_eq!(percent(101, 100), Some(100));
        let results = Rc::new(RefCell::new(Vec::new()));
        let out = results.clone();
        observe(
            move |v| out.borrow_mut().push(v),
            || {
                for _ in items(0..4) {}
                observe(|v| assert_eq!(v, 20), || report(1, 5));
                std::thread::spawn(|| report(1, 3)).join().unwrap();
                report(751, 1000);
                report(1000, 1000);
            },
        );
        report(1, 2);
        assert_eq!(*results.borrow(), [0, 25, 50, 75, 100]);
    }
}
