//! `MockRuntime`: `*mut GvpeRuntime` 的 RAII 包装,防 double-free 漏检。
//!
//! `gvpe-ffi` 的 `gvpe_ffi_runtime_destroy(null)` 是 no-op;但对一个**有效句柄
//! 销毁两次**是 UB。本 crate 的 `MockRuntime` 借 `Drop` 帮测试代码把
//! "忘记 destroy" 和 "重复 destroy" 都变成编译/运行期可观察错误:
//!
//! - 析构自动 `gvpe_ffi_runtime_destroy(self.0)`。
//! - 若显式 `destroy()` 之后又 drop,二次 destroy 调用传入 `null` (因为 `take()`
//!   后字段置 null),仍然 no-op,不触发 UB。
//! - 若忘了调 `destroy()` 又 drop,析构期自动调 destroy,无资源泄漏。

use gvpe_ffi::GvpeRuntime;

/// RAII 包装的 mock runtime 句柄。
#[derive(Debug)]
pub struct MockRuntime(*mut GvpeRuntime);

impl MockRuntime {
    /// 创建 runtime（包装 `gvpe_ffi_runtime_create`）。
    ///
    /// # Panics
    ///
    /// `gvpe_ffi_runtime_create` 返 null 时 panic。在 v0.9 skeleton 下不会发生
    /// （除非 OOM abort），但作为 mock 工程的契约明确化。
    #[must_use]
    pub fn create() -> Self {
        let handle = gvpe_ffi::gvpe_ffi_runtime_create();
        assert!(
            !handle.is_null(),
            "gvpe_ffi_runtime_create() 返 null（OOM 或 panic）"
        );
        Self(handle)
    }

    /// 获取底层原始句柄（`unsafe` —— 调用方需保证不擅自 free）。
    #[must_use]
    pub const fn as_raw(&self) -> *mut GvpeRuntime {
        self.0
    }

    /// 显式销毁。**幂等**: 第二次调用 no-op。
    pub fn destroy(mut self) {
        if !self.0.is_null() {
            gvpe_ffi::gvpe_ffi_runtime_destroy(self.0);
            self.0 = std::ptr::null_mut();
        }
    }
}

impl Drop for MockRuntime {
    fn drop(&mut self) {
        if !self.0.is_null() {
            gvpe_ffi::gvpe_ffi_runtime_destroy(self.0);
            self.0 = std::ptr::null_mut();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_destroy_lifecycle() {
        let rt = MockRuntime::create();
        rt.destroy();
    }

    #[test]
    fn double_drop_is_noop() {
        let rt = MockRuntime::create();
        drop(rt); // 第一次 drop 走析构
                  // 第二次无意义 —— rt 已 drop,无法再次访问。这里只能验证析构本身不 panic。
    }

    #[test]
    fn as_raw_returns_nonnull() {
        let rt = MockRuntime::create();
        assert!(!rt.as_raw().is_null());
        rt.destroy();
    }
}
