use std::time::Duration;

/// An answer comes a few frames late, reading it earlier would stop the program.
const QUERIES: usize = 4;

/// Measures how long the graphics card works on a frame.
pub(super) struct GpuTimer {
    queries: [u32; QUERIES],
    frame: usize,
    last: Duration,
}

impl Default for GpuTimer {
    fn default() -> Self {
        let mut queries = [0; QUERIES];
        unsafe { gl::GenQueries(QUERIES as i32, queries.as_mut_ptr()) };
        Self { queries, frame: 0, last: Duration::ZERO }
    }
}

impl GpuTimer {
    pub fn begin(&mut self) {
        let query = self.queries[self.frame % QUERIES];
        if self.frame >= QUERIES {
            let (mut ready, mut time) = (0, 0);
            unsafe {
                gl::GetQueryObjectiv(query, gl::QUERY_RESULT_AVAILABLE, &mut ready);
                if ready != 0 {
                    gl::GetQueryObjectui64v(query, gl::QUERY_RESULT, &mut time);
                    self.last = Duration::from_nanos(time);
                }
            }
        }
        unsafe { gl::BeginQuery(gl::TIME_ELAPSED, query) };
    }

    /// Returns the newest answer.
    pub fn end(&mut self) -> Duration {
        unsafe { gl::EndQuery(gl::TIME_ELAPSED) };
        self.frame += 1;
        self.last
    }
}

impl Drop for GpuTimer {
    fn drop(&mut self) {
        unsafe { gl::DeleteQueries(QUERIES as i32, self.queries.as_ptr()) }
    }
}
