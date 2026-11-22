//! 极简预处理器：本机没有 gcc，windres 又必须先跑一遍预处理。
//! 这里忽略所有选项，把最后一个参数（rc 文件）原样输出到 stdout。
use std::io::Write;

fn main() {
    let mut last: Option<String> = None;
    for a in std::env::args().skip(1) {
        if !a.starts_with('-') {
            last = Some(a);
        }
    }
    let Some(path) = last else { std::process::exit(1) };
    let Ok(data) = std::fs::read(&path) else { std::process::exit(1) };
    let out = std::io::stdout();
    let mut lock = out.lock();
    let _ = lock.write_all(&data);
    let _ = lock.flush();
}
