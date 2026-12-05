use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::ui;
use crate::util;

pub fn run(args: &[String]) -> Result<(), String> {
    let mut files: Vec<PathBuf> = Vec::new();
    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            value if value.starts_with('-') => {
                return Err(format!("未知选项: {value}"));
            }
            value => files.push(PathBuf::from(value)),
        }
    }

    let (source, target) = match files.len() {
        0 => {
            print_help();
            return Ok(());
        }
        2 => (files[0].clone(), files[1].clone()),
        _ => return Err("需要两个文件: nya replace <替换文件> <被替换文件>".to_owned()),
    };

    if !source.is_file() {
        return Err(format!("找不到替换文件: {}", source.display()));
    }
    if target.exists() && !target.is_file() {
        return Err(format!("被替换的不像文件喵: {}", target.display()));
    }
    if let (Ok(a), Ok(b)) = (source.canonicalize(), target.canonicalize())
        && a == b
    {
        return Err("两个文件一样喵，不用替换。".to_owned());
    }

    ui::header(ui::ICON_REPLACE, "替换文件喵", "把替换文件搬到目标位置喵");
    println!(
        "  {}  {}",
        ui::paint("替换文件喵", ui::OVERLAY1),
        ui::paint(util::pretty_path(&source), ui::MAUVE)
    );
    println!(
        "  {}  {}",
        ui::paint("被替换文件喵", ui::OVERLAY1),
        ui::paint(util::pretty_path(&target), ui::TEXT)
    );
    println!();
    if target.exists() {
        ui::hint("旧文件会被直接覆盖喵。");
    }

    replace(&source, &target)?;

    println!();
    ui::success("替换完成喵。");
    println!(
        "  {}  {}",
        ui::paint("位置喵", ui::OVERLAY1),
        ui::paint(util::pretty_path(&target), ui::MAUVE)
    );
    println!();
    Ok(())
}

fn replace(source: &Path, target: &Path) -> Result<(), String> {
    match fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => copy_across(source, target),
        Err(error) => Err(format!("替换失败喵: {error}")),
    }
}

// 跨磁盘先复制到目标旁边的临时文件，再原子改名，失败时旧文件还在喵
fn copy_across(source: &Path, target: &Path) -> Result<(), String> {
    let Some(name) = target.file_name() else {
        return Err(format!("目标路径不合法喵: {}", target.display()));
    };
    let parent = target
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let temp = parent.join(format!(
        ".{}.nya-{}",
        name.to_string_lossy(),
        std::process::id()
    ));

    if let Err(error) = fs::copy(source, &temp) {
        let _ = fs::remove_file(&temp);
        return Err(format!("复制失败喵: {error}"));
    }
    if let Err(error) = fs::rename(&temp, target) {
        let _ = fs::remove_file(&temp);
        return Err(format!("替换失败喵: {error}"));
    }
    if let Err(error) = fs::remove_file(source) {
        return Err(format!("替换好了，但删不掉源文件喵: {error}"));
    }
    Ok(())
}

fn print_help() {
    println!();
    println!(
        "  {}  {}",
        ui::paint(ui::ICON_REPLACE, ui::MAUVE),
        ui::paint_bold("替换文件喵", ui::TEXT)
    );
    println!();
    println!(
        "  {}",
        ui::paint("用法: nya replace <替换文件> <被替换文件>", ui::TEXT)
    );
    println!();
    println!(
        "  {}",
        ui::paint(
            "第一个文件会搬到第二个文件的位置，旧文件被覆盖喵。",
            ui::OVERLAY1
        )
    );
    println!(
        "  {}",
        ui::paint("跨磁盘也可以替换，源文件会被移走喵。", ui::OVERLAY1)
    );
    println!();
}
