use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use crate::ui;
use crate::util;

pub fn run(args: &[String]) -> Result<(), String> {
    let mut target: Option<PathBuf> = None;
    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            value if value.starts_with('-') => {
                return Err(format!("未知选项: {value}"));
            }
            value => {
                if target.is_some() {
                    return Err("一次只能看一个文件喵".to_owned());
                }
                target = Some(util::expand_tilde(value));
            }
        }
    }

    let Some(path) = target else {
        print_help();
        return Ok(());
    };
    let meta = fs::symlink_metadata(&path)
        .map_err(|error| format!("找不到文件喵: {}: {error}", path.display()))?;
    let kind = meta.file_type();
    let icon = if kind.is_symlink() {
        ui::ICON_LINK
    } else if kind.is_dir() {
        ui::ICON_FOLDER
    } else if kind.is_file() {
        ui::ICON_FILE
    } else {
        ui::ICON_INFO
    };

    ui::header(icon, "文件信息喵", "看看这个文件是什么喵");
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let absolute = absolute_display(&path);
    let current = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let relative = relative_path(&absolute, &current);
    field(icon, "名称喵", &name, ui::TEXT);
    field(
        ui::ICON_FOLDER_OPEN,
        "相对路径喵",
        &relative.display().to_string(),
        ui::TEXT,
    );
    field(
        ui::ICON_FOLDER,
        "绝对路径喵",
        &absolute.display().to_string(),
        ui::MAUVE,
    );
    field(ui::ICON_TAG, "类型喵", kind_name(&kind), ui::LAVENDER);
    if kind.is_dir() {
        let count = match fs::read_dir(&path) {
            Ok(entries) => format!("{} 项", entries.count()),
            Err(_) => "无法读取".to_owned(),
        };
        field(ui::ICON_FOLDER_OPEN, "内容喵", &count, ui::TEXT);
    }
    if kind.is_symlink() {
        if let Ok(link) = fs::read_link(&path) {
            field(
                ui::ICON_LINK,
                "指向喵",
                &link.display().to_string(),
                ui::MAUVE,
            );
            let (icon, label, color) = if path.exists() {
                (ui::ICON_CHECK, "有效", ui::GREEN)
            } else {
                (ui::ICON_WARNING, "失效（目标不存在）", ui::RED)
            };
            field(icon, "目标状态喵", label, color);
        }
    }

    let has_file = util::command_exists("file");
    let format = if has_file {
        file_output(&path, false)
    } else {
        None
    };
    if has_file && let Some(mime) = file_output(&path, true) {
        field(ui::ICON_GLOBE, "MIME 喵", &mime, ui::OVERLAY2);
    }

    if !kind.is_dir() {
        field(
            ui::ICON_HDD,
            "大小喵",
            &format!("{} · {} 字节", util::human_size(meta.len()), meta.len()),
            ui::TEXT,
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        field(ui::ICON_LOCK, "权限喵", &permissions(&meta), ui::TEXT);
        field(
            ui::ICON_USER,
            "所有者喵",
            &id_name("/etc/passwd", meta.uid()),
            ui::TEXT,
        );
        field(
            ui::ICON_USERS,
            "所属组喵",
            &id_name("/etc/group", meta.gid()),
            ui::TEXT,
        );
        if !kind.is_dir() {
            field(
                ui::ICON_LINK,
                "硬链接喵",
                &meta.nlink().to_string(),
                ui::OVERLAY2,
            );
        }
        field(
            ui::ICON_DATABASE,
            "inode 喵",
            &meta.ino().to_string(),
            ui::OVERLAY2,
        );
    }
    if let Ok(time) = meta.modified() {
        field(ui::ICON_CLOCK, "修改时间喵", &format_time(time), ui::TEXT);
    }
    if let Ok(time) = meta.accessed() {
        field(ui::ICON_EYE, "访问时间喵", &format_time(time), ui::TEXT);
    }
    if let Ok(time) = meta.created() {
        field(
            ui::ICON_CALENDAR,
            "创建时间喵",
            &format_time(time),
            ui::TEXT,
        );
    }
    if let Some(description) = format {
        field_wrapped(ui::ICON_FILE_CODE, "格式喵", &description, ui::OVERLAY2);
    }
    if !has_file {
        ui::hint("没找到 file 命令喵，格式识别已跳过。");
    }
    println!();
    Ok(())
}

fn field(icon: &str, label: &str, value: &str, color: ui::Rgb) {
    let padding = 14usize.saturating_sub(util::display_width(label));
    println!(
        "  {}  {}{}  {}",
        ui::paint(icon, ui::MAUVE),
        ui::paint(label, ui::OVERLAY1),
        " ".repeat(padding),
        ui::paint(value, color)
    );
}

fn field_wrapped(icon: &str, label: &str, value: &str, color: ui::Rgb) {
    let padding = 14usize.saturating_sub(util::display_width(label));
    let indent = 2 + util::display_width(icon) + 2 + 14 + 2;
    let width = ui::terminal_width().saturating_sub(indent).max(8);
    let mut line = String::new();
    let mut used = 0usize;
    let mut first = true;
    for character in value.chars() {
        let char_width = util::char_width(character);
        if used > 0 && used + char_width > width {
            print_line(icon, label, padding, indent, &line, color, first);
            first = false;
            line.clear();
            used = 0;
        }
        line.push(character);
        used += char_width;
    }
    print_line(icon, label, padding, indent, &line, color, first);
}

fn print_line(
    icon: &str,
    label: &str,
    padding: usize,
    indent: usize,
    line: &str,
    color: ui::Rgb,
    first: bool,
) {
    if first {
        println!(
            "  {}  {}{}  {}",
            ui::paint(icon, ui::MAUVE),
            ui::paint(label, ui::OVERLAY1),
            " ".repeat(padding),
            ui::paint(line, color)
        );
    } else {
        println!("{}{}", " ".repeat(indent), ui::paint(line, color));
    }
}

fn absolute_display(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let Some(name) = absolute.file_name() else {
        return absolute.canonicalize().unwrap_or(absolute);
    };
    match absolute.parent().map(Path::canonicalize) {
        Some(Ok(parent)) => parent.join(name),
        _ => absolute,
    }
}

fn relative_path(path: &Path, base: &Path) -> PathBuf {
    let target: Vec<_> = path.components().collect();
    let start: Vec<_> = base.components().collect();
    let common = target
        .iter()
        .zip(&start)
        .take_while(|(left, right)| left == right)
        .count();
    if common == 0 && path.is_absolute() {
        return path.to_path_buf();
    }
    let mut result = PathBuf::new();
    for _ in common..start.len() {
        result.push("..");
    }
    for component in &target[common..] {
        result.push(component.as_os_str());
    }
    if result.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        result
    }
}

#[cfg(unix)]
fn kind_name(kind: &fs::FileType) -> &'static str {
    use std::os::unix::fs::FileTypeExt;
    if kind.is_symlink() {
        "符号链接"
    } else if kind.is_dir() {
        "目录"
    } else if kind.is_file() {
        "普通文件"
    } else if kind.is_block_device() {
        "块设备"
    } else if kind.is_char_device() {
        "字符设备"
    } else if kind.is_fifo() {
        "命名管道"
    } else if kind.is_socket() {
        "套接字"
    } else {
        "未知"
    }
}

#[cfg(not(unix))]
fn kind_name(kind: &fs::FileType) -> &'static str {
    if kind.is_symlink() {
        "符号链接"
    } else if kind.is_dir() {
        "目录"
    } else if kind.is_file() {
        "普通文件"
    } else {
        "未知"
    }
}

#[cfg(unix)]
fn permissions(meta: &fs::Metadata) -> String {
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    let kind = meta.file_type();
    let prefix = if kind.is_symlink() {
        'l'
    } else if kind.is_dir() {
        'd'
    } else if kind.is_file() {
        '-'
    } else if kind.is_block_device() {
        'b'
    } else if kind.is_char_device() {
        'c'
    } else if kind.is_fifo() {
        'p'
    } else if kind.is_socket() {
        's'
    } else {
        '?'
    };
    let mode = meta.permissions().mode();
    let mut text = String::with_capacity(10);
    text.push(prefix);
    for (shift, special, marker) in [(6, 0o4000, 's'), (3, 0o2000, 's'), (0, 0o1000, 't')] {
        let bits = (mode >> shift) as u8 & 0o7;
        text.push(if bits & 0o4 != 0 { 'r' } else { '-' });
        text.push(if bits & 0o2 != 0 { 'w' } else { '-' });
        let executable = bits & 0o1 != 0;
        let special = mode & special != 0;
        text.push(match (executable, special) {
            (true, true) => marker,
            (false, true) => marker.to_ascii_uppercase(),
            (true, false) => 'x',
            (false, false) => '-',
        });
    }
    format!("{text} · {:04o}", mode & 0o7777)
}

#[cfg(unix)]
fn id_name(path: &str, id: u32) -> String {
    let name = fs::read_to_string(path).ok().and_then(|text| {
        text.lines().find_map(|line| {
            let mut fields = line.split(':');
            let name = fields.next()?;
            fields.next()?;
            let value = fields.next()?.parse::<u32>().ok()?;
            (value == id).then(|| name.to_owned())
        })
    });
    match name {
        Some(name) => format!("{name} ({id})"),
        None => id.to_string(),
    }
}

#[cfg(unix)]
fn format_time(time: SystemTime) -> String {
    use std::time::UNIX_EPOCH;
    let seconds = match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_secs() as libc::time_t,
        Err(error) => -(error.duration().as_secs() as libc::time_t),
    };
    let mut local: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&seconds, &mut local) }.is_null() {
        return "未知".to_owned();
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        local.tm_year + 1900,
        local.tm_mon + 1,
        local.tm_mday,
        local.tm_hour,
        local.tm_min,
        local.tm_sec
    )
}

#[cfg(not(unix))]
fn format_time(time: SystemTime) -> String {
    match time.duration_since(std::time::UNIX_EPOCH) {
        Ok(duration) => format!("{}（Unix 时间戳）", duration.as_secs()),
        Err(_) => "未知".to_owned(),
    }
}

fn file_output(path: &Path, mime: bool) -> Option<String> {
    let mut command = Command::new("file");
    command.arg("-b");
    if mime {
        command.arg("--mime");
    }
    command.arg("--").arg(path);
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_owned())
    }
}

fn print_help() {
    println!();
    println!(
        "  {}  {}",
        ui::paint(ui::ICON_FILE, ui::MAUVE),
        ui::paint_bold("文件信息喵", ui::TEXT)
    );
    println!();
    println!("  {}", ui::paint("用法: nya file <路径>", ui::TEXT));
    println!();
    println!(
        "  {}",
        ui::paint(
            "显示相对/绝对路径、类型、大小、权限、所有者、时间和 file 识别结果喵。",
            ui::OVERLAY1
        )
    );
    println!("  {}", ui::paint("目录和符号链接也能看喵。", ui::OVERLAY1));
    println!();
}
