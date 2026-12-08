#![forbid(unsafe_code)]
use command_processor::*;

fn main() {
    let (args, shells, shell) = live();
    println!("kernel cmdline: {} args", args.len());
    for a in &args {
        match a {
            CmdlineArg::KeyValue(k, v) => println!("  {k}={v}"),
            CmdlineArg::Flag(f) => println!("  {f}"),
            CmdlineArg::Positional(p) => println!("  {p}"),
        }
    }
    println!("boot mode: {}", boot_mode(&args));
    println!(
        "shell: {shell} (login={} )",
        is_login_shell(&shell, &shells)
    );
    println!("login shells: {}", shells.len());
    for s in &shells {
        println!("  {s}");
    }
    let f = security_findings(&args);
    if f.is_empty() {
        println!("cmdline findings: none");
    }
    for x in f {
        println!("finding: {x}");
    }
}
