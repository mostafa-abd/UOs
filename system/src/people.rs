//! The accounts of people on this computer, as /etc/passwd knows them. The first one was made while
//! installing and cannot be removed. The keeper makes the others.

use std::fs;

pub const FIRST: u32 = 1000;
/// The highest number of a person. It belongs to the guest, who has no password and keeps nothing.
pub const GUEST: u32 = 1050;
pub const GUEST_USER: &str = "guest";
/// Who is in this group cannot change the computer for others. Everybody else manages it.
pub const STANDARD: &str = "uos-standard";
pub const STANDARD_ID: u32 = 1060;

#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub user: String,
    pub name: String,
    pub uid: u32,
    pub gid: u32,
    pub home: String,
}

/// Reads the lines of /etc/passwd: name, x, number, group, full name, home, shell.
pub fn people_in(passwd: &str) -> Vec<Person> {
    let mut people: Vec<Person> = passwd
        .lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split(':').collect();
            let [user, _, uid, gid, about, home, ..] = parts[..] else { return None };
            let uid = uid.parse().ok().filter(|uid| (FIRST..=GUEST).contains(uid))?;
            let name = about.split(',').next().filter(|name| !name.is_empty()).unwrap_or(user);
            Some(Person { user: user.into(), name: name.into(), uid, gid: gid.parse().ok()?, home: home.into() })
        })
        .collect();
    people.sort_by_key(|person| person.uid);
    people
}

pub fn all() -> Vec<Person> {
    people_in(&fs::read_to_string("/etc/passwd").unwrap_or_default())
}

pub fn by_number(uid: u32) -> Option<Person> {
    all().into_iter().find(|person| person.uid == uid)
}

/// The names in the last part of a line of /etc/group.
pub fn members_in(groups: &str, group: &str) -> Vec<String> {
    let line = groups.lines().find(|line| line.split(':').next() == Some(group));
    let names = line.and_then(|line| line.split(':').nth(3)).unwrap_or_default();
    names.split(',').filter(|name| !name.is_empty()).map(str::to_owned).collect()
}

/// Whether the person may change the computer for everybody. `groups` is the text of /etc/group.
pub fn manages(person: &Person, groups: &str) -> bool {
    person.uid == FIRST || (person.uid != GUEST && !members_in(groups, STANDARD).contains(&person.user))
}

/// While this file is there, the desktop of this person is locked. Only root can make or remove it.
pub fn locked_file(uid: u32) -> String {
    if uid == FIRST { "/run/universal-os/locked".into() } else { format!("/run/universal-os/locked-{uid}") }
}

/// The small picture for the locked screen, in the form that bin/universal-os-lock/look.rs reads.
pub fn face_file(user: &str) -> String {
    format!("/var/lib/universal-os/faces/{user}")
}

pub fn good_user(user: &str, taken: &[String]) -> Result<(), String> {
    let good = user.len() <= 31
        && user.starts_with(|letter: char| letter.is_ascii_lowercase())
        && user.bytes().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'-');
    if !good || user.ends_with('-') {
        return Err("The account name must use small English letters and numbers, and begin with a letter".into());
    }
    if user == "live" || user == GUEST_USER || taken.iter().any(|name| name == user) {
        return Err("This account name belongs to the system. Choose another one".into());
    }
    Ok(())
}

pub fn good_name(name: &str) -> Result<(), String> {
    let bad = |letter: char| letter.is_control() || ":,=\\\"".contains(letter);
    if name.is_empty() || name.chars().count() > 64 || name.contains(bad) {
        return Err("The name is empty, too long, or contains a character that cannot be used".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_are_told_from_accounts_of_the_system() {
        let text = "root:x:0:0:root:/root:/bin/bash\nlina:x:1001:1001:Lina Adel,,,:/home/lina:/bin/bash\n\
                    mona:x:1000:1000:Mona Adel:/home/mona:/bin/bash\nnobody:x:65534:65534:nobody:/nonexistent:/bin/false\n\
                    guest:x:1050:1050::/home/guest:/bin/bash\nbroken:x:1002\n";
        let people = people_in(text);
        assert_eq!(people.iter().map(|person| person.user.as_str()).collect::<Vec<_>>(), ["mona", "lina", "guest"]);
        assert_eq!((people[1].name.as_str(), people[1].home.as_str()), ("Lina Adel", "/home/lina"));
        assert_eq!(people[2].name, "guest");
        assert_eq!(members_in("audio:x:29:\nuos-standard:x:1060:lina,guest\n", STANDARD), ["lina", "guest"]);
        assert!(members_in("uos-standard-2:x:1:lina\n", STANDARD).is_empty());
        let who = |groups: &str| people.iter().map(|person| manages(person, groups)).collect::<Vec<_>>();
        assert_eq!((who("uos-standard:x:1060:lina\n"), who("")), (vec![true, false, false], vec![true, true, false]));
        assert_eq!((locked_file(FIRST), locked_file(1001)), ("/run/universal-os/locked".into(), "/run/universal-os/locked-1001".into()));
    }

    #[test]
    fn names_cannot_break_the_lists_of_the_system() {
        assert!(good_user("lina-2", &["root".into()]).is_ok());
        for bad in ["", "Lina", "2lina", "lina-", "li:na", "../lina", "root", "live", "guest", "منى"] {
            assert!(good_user(bad, &["root".into()]).is_err(), "{bad}");
        }
        assert!(good_name("منى عادل").is_ok());
        for bad in ["", "a:b", "a\nb", "a,b"] {
            assert!(good_name(bad).is_err(), "{bad}");
        }
    }
}
