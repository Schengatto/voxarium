//! Windows keeps other devices out until a rule of its firewall lets them in, and the background service, which has no
//! window, often never gets the chance to ask. Here Voxarium reads whether the way is open and, only when the person presses the
//! button, asks Windows to open it: the confirmation is the one of Windows, given to its own program.
use anyhow::Result;
#[cfg(windows)]
use crate::tr;
#[cfg(windows)]
use anyhow::{Context, bail};
use serde_json::{Value, json};

#[cfg(any(windows, test))]
const RULES: &str = r"HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy";

/// What the rules in the registry say about this program and port, on a network of this kind ("Private", "Public", "Domain").
/// A rule that blocks wins over the ones that allow: Windows adds it by itself when its question is dismissed.
#[cfg(any(windows, test))]
fn judge(rules: &str, exe: &str, port: u16, kind: &str) -> &'static str {
    // reg.exe writes letters with accents in its own way: they are left out of the comparison.
    let plain = |t: &str| t.chars().filter(char::is_ascii).collect::<String>().replace('?', "").to_lowercase();
    let (exe, port) = (plain(exe), port.to_string());
    let mut open = false;
    for l in rules.lines().filter_map(|l| l.split_once("|Action=").map(|x| format!("Action={}", x.1))) {
        let all = |k: &str| l.split('|').filter_map(|f| f.strip_prefix(k)?.strip_prefix('=')).map(str::to_string).collect::<Vec<_>>();
        let fits = |k: &str, v: &str| { let a = all(k); a.is_empty() || a.iter().any(|x| x == v) };
        let app = all("App");
        // Rules for everything, or for services and packaged apps, say nothing about Voxarium.
        let ours = app.first().map_or(!all("LPort").is_empty(), |a| plain(a) == exe) && all("Svc").is_empty() && all("AppPkgId").is_empty();
        if ours && fits("Active", "TRUE") && fits("Dir", "In") && fits("Protocol", "6") && fits("LPort", &port) && fits("Profile", kind) {
            if l.starts_with("Action=Block") {
                return "blocked";
            }
            open = true;
        }
    }
    if open { "open" } else { "closed" }
}

/// The two commands for netsh, in one line for cmd: away the old rules of this program, blocks included, then the new one.
/// Only this program, only this port, only addresses of private networks.
#[cfg(any(windows, test))]
fn commands(netsh: &str, exe: &str, port: u16, public: bool) -> Option<String> {
    if exe.contains(['%', '"', '!', '\n']) {
        return None;
    }
    let profile = if public { "private,domain,public" } else { "private,domain" };
    Some(format!("/d /s /c \"\"{netsh}\" advfirewall firewall delete rule name=all dir=in program=\"{exe}\" & \"{netsh}\" advfirewall firewall add rule \
        name=\"Voxarium\" dir=in action=allow enable=yes protocol=TCP localport={port} profile={profile} \
        remoteip=LocalSubnet,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,100.64.0.0/10 program=\"{exe}\"\""))
}

#[cfg(windows)]
fn powershell(script: &str, env: &[(&str, &str)]) -> Result<std::process::Output> {
    let mut c = std::process::Command::new(crate::access::windows_program(r"WindowsPowerShell\v1.0\powershell.exe"));
    c.args(["-NoProfile", "-NonInteractive", "-Command", script]).envs(env.iter().copied()).stdin(std::process::Stdio::null());
    Ok(crate::app::nascosto(&mut c).output()?)
}
#[cfg(windows)]
fn reg(args: &[&str]) -> String {
    crate::app::nascosto(std::process::Command::new(crate::access::windows_program("reg.exe")).arg("query").args(args)).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}
/// Private, Public or Domain: how Windows was told to treat the network this computer is using.
#[cfg(windows)]
fn kind() -> &'static str {
    let Some(ip) = crate::local_ip() else { return "Private" };
    let o = powershell("(Get-NetConnectionProfile -InterfaceIndex (Get-NetIPAddress -IPAddress $env:VOX_IP).InterfaceIndex).NetworkCategory", &[("VOX_IP", &ip.to_string())]);
    let t = o.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    // A network that Windows has not identified yet is treated as public.
    if t.starts_with("Private") { "Private" } else if t.starts_with("Domain") { "Domain" } else { "Public" }
}

/// `state` is null where there is nothing to say: other systems, or a firewall of someone else.
#[cfg(windows)]
pub fn state() -> Result<Value> {
    let kind = kind();
    let policy = match kind { "Public" => "PublicProfile", "Domain" => "DomainProfile", _ => "StandardProfile" };
    let off = reg(&[&format!(r"{RULES}\{policy}"), "/v", "EnableFirewall"]).lines().any(|l| l.contains("REG_DWORD") && l.trim_end().ends_with("0x0"));
    let exe = std::env::current_exe()?;
    let state = if off { "open" } else { judge(&reg(&[&format!(r"{RULES}\FirewallRules")]), &exe.to_string_lossy(), crate::PORTA_RETE, kind) };
    Ok(json!({"state": state, "public": kind == "Public", "system": "windows"}))
}
#[cfg(not(windows))]
pub fn state() -> Result<Value> {
    Ok(json!({"state": null, "public": false, "system": std::env::consts::OS}))
}

#[cfg(windows)]
pub fn open() -> Result<Value> {
    let exe = std::env::current_exe()?;
    let netsh = crate::access::windows_program("netsh.exe");
    let line = commands(&netsh.to_string_lossy(), &exe.to_string_lossy(), crate::PORTA_RETE, kind() == "Public")
        .with_context(|| tr!("La cartella di Voxarium ha un nome con caratteri speciali: apri la porta {} a mano, da Windows Defender Firewall.", "The folder of Voxarium has special characters in its name: open port {} by hand, in Windows Defender Firewall.", crate::PORTA_RETE))?;
    let cmd = crate::access::windows_program("cmd.exe");
    let o = powershell("$ErrorActionPreference='Stop'; Start-Process -FilePath $env:VOX_CMD -ArgumentList $env:VOX_LINE -Verb RunAs -WindowStyle Hidden -Wait", &[("VOX_CMD", &cmd.to_string_lossy()), ("VOX_LINE", &line)])?;
    let after = state()?;
    if after["state"] != "open" {
        let why = String::from_utf8_lossy(&o.stderr).trim().to_string();
        if o.status.success() {
            bail!(tr!("Windows non ha aperto il passaggio. Su un computer aziendale può averlo deciso chi lo amministra.", "Windows did not open the way. On a work computer its administrator may have decided so."));
        }
        return Err(anyhow::anyhow!(why).context(tr!("Il permesso non è stato dato, e il firewall è rimasto com’era. Premi di nuovo e scegli Sì quando Windows lo chiede.", "The permission was not given, and the firewall is as it was. Press again and choose Yes when Windows asks.")));
    }
    Ok(after)
}
#[cfg(not(windows))]
pub fn open() -> Result<Value> {
    state()
}

#[cfg(test)]
mod tests {
    use super::*;
    const EXE: &str = r"C:\Users\Zoè\AppData\Local\Programs\Voxarium\voxarium.exe";
    fn rule(fields: &str) -> String {
        format!("    {{0A1B}}    REG_SZ    v2.32|{fields}|")
    }

    #[test]
    fn the_rules_are_read_as_windows_does() {
        let app = r"App=C:\users\zo?\appdata\local\programs\voxarium\voxarium.exe";
        let j = |r: &[String], kind| judge(&r.join("\r\n"), EXE, 8766, kind);
        let allow = rule(&format!("Action=Allow|Active=TRUE|Dir=In|Protocol=6|Profile=Domain|Profile=Private|LPort=8766|RA4=LocalSubnet|{app}|Name=Voxarium"));
        let block = rule(&format!("Action=Block|Active=TRUE|Dir=In|Protocol=6|Profile=Public|{app}|Name=voxarium.exe"));
        assert_eq!(j(&[], "Private"), "closed");
        assert_eq!(j(std::slice::from_ref(&allow), "Private"), "open");
        assert_eq!(j(std::slice::from_ref(&allow), "Public"), "closed");
        assert_eq!(j(&[allow.clone(), block.clone()], "Private"), "open");
        assert_eq!(j(&[allow.clone(), block], "Public"), "blocked");
        // Not about Voxarium: switched off, going out, another port, another program, a service, everything.
        for r in [format!("Action=Allow|Active=FALSE|Dir=In|{app}"), format!("Action=Allow|Active=TRUE|Dir=Out|{app}"), format!("Action=Allow|Active=TRUE|Dir=In|Protocol=17|{app}"),
            format!("Action=Allow|Active=TRUE|Dir=In|LPort=80|{app}"), r"Action=Allow|Active=TRUE|Dir=In|App=C:\x.exe".into(), "Action=Allow|Active=TRUE|Dir=In|LPort=8766|Svc=x".into(), "Action=Allow|Active=TRUE|Dir=In|Name=All".into()] {
            assert_eq!(j(&[rule(&r)], "Private"), "closed", "{r}");
        }
        assert_eq!(j(&[rule("Action=Allow|Active=TRUE|Dir=In|Protocol=6|LPort=8766|Name=By hand")], "Public"), "open");
        assert!(RULES.starts_with("HKLM"));
    }
    #[test]
    fn a_name_cannot_add_commands() {
        assert!(commands("netsh", r"C:\a%PATH%\voxarium.exe", 8766, false).is_none());
        assert!(commands("netsh", "C:\\a\" & calc & \"\\voxarium.exe", 8766, false).is_none());
        let c = commands("netsh", r"C:\Tom & Ann\voxarium.exe", 8766, false).unwrap();
        assert!(c.contains(r#"program="C:\Tom & Ann\voxarium.exe" & "netsh""#) && !c.contains("public"), "{c}");
        assert!(commands("netsh", EXE, 8766, true).unwrap().contains("profile=private,domain,public"));
    }
}
