//! A pure compute interface. No WASI, host calls, inherited environment or files.
use super::*;
pub fn evaluate(bytes: &[u8], value: i32) -> Result<Value> {
    use wasmi::{Config, Engine, Linker, Module, Store, StoreLimitsBuilder};
    ensure!(bytes.len() <= 262144, "Module exceeds 256 KiB");
    let mut config = Config::default();
    config.consume_fuel(true);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, bytes)?;
    ensure!(module.imports().next().is_none(), "No imports allowed");
    let limits = StoreLimitsBuilder::new()
        .memory_size(16 * 1024 * 1024)
        .memories(1)
        .tables(1)
        .table_elements(4096)
        .build();
    let mut store = Store::new(&engine, limits);
    store.limiter(|s| s);
    store.set_fuel(1_000_000)?;
    let instance = Linker::new(&engine).instantiate_and_start(&mut store, &module)?;
    let result = instance
        .get_typed_func::<i32, i32>(&store, "run")?
        .call(&mut store, value)?;
    Ok(json!({"value":result}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits() {
        let mut m =
            b"\0asm\x01\0\0\0\x01\x06\x01\x60\x01\x7f\x01\x7f\x03\x02\x01\0\x07\x07\x01\x03run\0\0"
                .to_vec();
        let mut ok = m.clone();
        ok.extend(b"\x0a\x06\x01\x04\0\x20\0\x0b");
        assert_eq!(evaluate(&ok, 27).unwrap()["value"], 27);
        m.extend(b"\x0a\x0b\x01\x09\0\x03\x40\x0c\0\x0b\x20\0\x0b");
        assert!(evaluate(&m, 0).unwrap_err().to_string().contains("fuel"));
        let import = b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0\x02\x07\x01\x01a\x01b\0\0";
        assert!(
            evaluate(import, 1)
                .unwrap_err()
                .to_string()
                .contains("No imports")
        );
        let memory = b"\0asm\x01\0\0\0\x05\x04\x01\0\x81\x02";
        assert!(evaluate(memory, 0).is_err());
        assert!(evaluate(&vec![0; 262145], 1).is_err());
    }
}
