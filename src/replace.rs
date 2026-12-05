use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::ui;
use crate::util;

pub fn run(args: &[String]) -> Result<(), String> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut backup: Option<bool> = None;
    let mut keep_source: Option<bool> = None;
    let mut create_parents: Option<bool> = None;
    let mut dry_run = false;

    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            "--backup" => backup = Some(true),
            "--no-backup" => backup = Some(false),
            "--keep" => keep_source = Some(true),
            "--move" => keep_source = Some(false),
            "--mkdir" => create_parents = Some(true),
            "--no-mkdir" => create_parents = Some(false),
            "-n" | "--dry-run" => dry_run = true,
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
    if same_file(&source, &target) {
        return Err("两个文件一样喵，不用替换。".to_owned());
    }

    let config = Config::load()?;
    let backup = backup.unwrap_or(config.replace_backup);
    let keep_source = keep_source.unwrap_or(config.replace_keep_source);
    let create_parents = create_parents.unwrap_or(config.replace_create_parents);

    let mut create_dir = false;
    if let Some(parent) = path_parent(&target) {
        if !parent.exists() {
            if !create_parents {
                return Err(format!(
                    "目标目录不存在喵: {}\n加 --mkdir 让它自动创建",
                    parent.display()
                ));
            }
            create_dir = true;
            if !dry_run {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("创建目标目录失败喵: {error}"))?;
            }
        } else if !parent.is_dir() {
            return Err(format!("目标目录不像目录喵: {}", parent.display()));
        }
    }

    let target_exists = target.exists();
    let backup_path =
        (backup && target_exists).then(|| with_suffix(&target, &config.replace_backup_suffix));
    if let Some(path) = &backup_path
        && same_file(&source, path)
    {
        return Err(format!(
            "备份文件会和源文件撞名喵: {}\n换个备份后缀，或加 --no-backup",
            path.display()
        ));
    }

    ui::header(
        ui::ICON_REPLACE,
        if dry_run {
            "替换预演喵"
        } else {
            "替换文件喵"
        },
        if dry_run {
            "只看不做喵"
        } else {
            "把替换文件搬到目标位置喵"
        },
    );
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
    println!(
        "  {}  {}",
        ui::paint("方式喵", ui::OVERLAY1),
        ui::paint(
            if keep_source {
                "复制（保留源文件）"
            } else {
                "移动（源文件搬走）"
            },
            ui::TEXT
        )
    );
    println!(
        "  {}  {}",
        ui::paint("备份喵", ui::OVERLAY1),
        match &backup_path {
            Some(path) => ui::paint(util::pretty_path(path), ui::MAUVE),
            None if backup => ui::paint("目标不存在，不用备份喵", ui::OVERLAY2),
            None => ui::paint("关闭", ui::OVERLAY2),
        }
    );
    println!();

    if dry_run {
        if create_dir {
            ui::hint("目标目录不存在，运行时会自动创建喵。");
        }
        if backup_path.is_some() {
            ui::hint("旧文件会先备份，再被覆盖喵。");
        } else if target_exists {
            ui::hint("旧文件会被直接覆盖喵（--backup 可先备份）。");
        }
        ui::hint("预演模式：不会改动任何文件喵。");
        println!();
        return Ok(());
    }

    if let Some(path) = &backup_path {
        fs::copy(&target, path).map_err(|error| format!("备份失败喵: {error}"))?;
    }
    if keep_source {
        copy_across(&source, &target)?;
    } else {
        move_replace(&source, &target)?;
    }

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

fn move_replace(source: &Path, target: &Path) -> Result<(), String> {
    match fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            copy_across(source, target)?;
            fs::remove_file(source).map_err(|error| format!("替换好了，但删不掉源文件喵: {error}"))
        }
        Err(error) => Err(format!("替换失败喵: {error}")),
    }
}

// 先复制到目标旁边的临时文件，再原子改名，失败时旧文件还在喵
fn copy_across(source: &Path, target: &Path) -> Result<(), String> {
    let Some(name) = target.file_name() else {
        return Err(format!("目标路径不合法喵: {}", target.display()));
    };
    let parent = path_parent(target).unwrap_or(Path::new("."));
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
    Ok(())
}

fn path_parent(path: &Path) -> Option<&Path> {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(suffix);
    PathBuf::from(value)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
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
        ui::paint("用法: nya replace <替换文件> <被替换文件> [选项]", ui::TEXT)
    );
    println!();
    println!("  {}", ui::paint_bold("选项", ui::LAVENDER));
    println!(
        "    {}",
        ui::paint("--backup / --no-backup    覆盖前备份旧文件", ui::TEXT)
    );
    println!(
        "    {}",
        ui::paint("--keep / --move          保留 / 移走源文件", ui::TEXT)
    );
    println!(
        "    {}",
        ui::paint("--mkdir / --no-mkdir     自动创建目标目录", ui::TEXT)
    );
    println!(
        "    {}",
        ui::paint("-n, --dry-run            只看会做什么", ui::TEXT)
    );
    println!();
    println!(
        "  {}",
        ui::paint(
            "默认值来自 [replace] 区块，命令行选项会覆盖配置喵。",
            ui::OVERLAY1
        )
    );
    println!(
        "  {}",
        ui::paint("跨磁盘也可以替换，备份后缀默认 .bak 喵。", ui::OVERLAY1)
    );
    println!();
}
