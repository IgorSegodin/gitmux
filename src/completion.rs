//! Shell completion.
//!
//! The bash script reuses git's own completion: it rewrites the command line
//! to `git -C <repo> ...` and calls git's completion function. When more than
//! one repository is in scope, git's `__git` helper (through which it runs
//! every query, such as listing branches) is briefly replaced by
//! `gitmux --complete-git`, which runs the query in every repository and
//! merges the answers.

use std::collections::HashSet;
use std::path::Path;

use crate::discover::Repo;
use crate::git;

/// Runs a git query in every repo and returns the distinct output lines, in
/// order of first appearance. Fails only if git failed everywhere.
pub fn complete_git(repos: &[Repo], args: &[String]) -> Option<Vec<String>> {
    let mut outputs: Vec<Option<String>> = vec![None; repos.len()];
    git::for_each_parallel(
        repos,
        |repo| git::capture(&repo.path, args),
        |i, result| {
            if let Ok(out) = result
                && out.status.success()
            {
                outputs[i] = Some(String::from_utf8_lossy(&out.stdout).into_owned());
            }
        },
    );
    if outputs.iter().all(Option::is_none) {
        return None;
    }
    Some(merge_distinct(outputs.iter().flatten().map(String::as_str)))
}

/// Merges outputs line by line, keeping the first occurrence of each line.
pub fn merge_distinct<'a>(outputs: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut lines = Vec::new();
    for output in outputs {
        for line in output.lines() {
            if seen.insert(line) {
                lines.push(line.to_string());
            }
        }
    }
    lines
}

/// The completion script for `shell`. `exe` is the gitmux binary printing it:
/// the script calls that binary, so completion also works when `gitmux` is an
/// alias or not on PATH.
pub fn script(shell: &str, exe: Option<&Path>) -> Option<String> {
    match shell {
        "bash" => {
            let exe = exe.map_or(String::new(), |p| p.to_string_lossy().into_owned());
            Some(BASH.replace("@GITMUX_BIN@", &bash_quote(&exe)))
        }
        _ => None,
    }
}

/// Quotes `s` as a single bash word.
fn bash_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

pub const BASH: &str = r#"# gitmux bash completion. Load it with: eval "$(gitmux --completion bash)"

# Runs the gitmux that printed this script (or, if that file is gone, the one
# on PATH). `command gitmux` alone would miss a gitmux that is only an alias.
_gitmux_bin=@GITMUX_BIN@
_gitmux_run() {
    if [[ -x $_gitmux_bin ]]; then
        "$_gitmux_bin" "$@"
    else
        command gitmux "$@"
    fi
}

_gitmux_load_git_completion() {
    declare -F __git_main >/dev/null && return 0
    local loader file
    for loader in _comp_load __load_completion _completion_loader; do
        if declare -F "$loader" >/dev/null; then
            "$loader" git >/dev/null 2>&1
            declare -F __git_main >/dev/null && return 0
        fi
    done
    for file in \
        /usr/share/bash-completion/completions/git \
        /opt/homebrew/etc/bash_completion.d/git-completion.bash \
        /usr/local/etc/bash_completion.d/git-completion.bash \
        /usr/share/git/completion/git-completion.bash \
        /Library/Developer/CommandLineTools/usr/share/git-core/git-completion.bash
    do
        if [[ -r $file ]]; then
            source "$file" >/dev/null 2>&1
            declare -F __git_main >/dev/null && return 0
        fi
    done
    return 1
}

_gitmux_reply() {
    mapfile -t COMPREPLY < <(compgen -W "$1" -- "$2")
    # Completion runs with -o nospace (as git's does), so add the space here.
    COMPREPLY=("${COMPREPLY[@]/%/ }")
}

# Completes after `gitmux ... sync`; $1 is the index of `sync`. Uses the
# scope and repos arrays of _gitmux.
_gitmux_complete_sync() {
    local i=$1 cur=${COMP_WORDS[COMP_CWORD]} prev=${COMP_WORDS[COMP_CWORD-1]} j
    if (( COMP_CWORD == i + 1 )); then
        _gitmux_reply "pull push" "$cur"
        return
    fi
    # Repository options may also follow `sync pull`.
    for (( j = i + 2; j < COMP_CWORD - 1; j++ )); do
        case ${COMP_WORDS[j]} in
            -r|--repo) repos+=(-r "${COMP_WORDS[j+1]}") ;;
            -d|--depth) scope+=(-d "${COMP_WORDS[j+1]}") ;;
        esac
    done
    case $prev in
        --from)
            _gitmux_reply "$(_gitmux_run "${scope[@]}" "${repos[@]}" --complete-git -- \
                for-each-ref '--format=%(refname:lstrip=3)' refs/remotes 2>/dev/null | grep -vx HEAD)" "$cur"
            return ;;
        -r|--repo)
            _gitmux_reply "$(_gitmux_run "${scope[@]}" --list-repos 2>/dev/null)" "$cur"
            return ;;
        -d|--depth) return ;;
    esac
    case ${COMP_WORDS[i+1]} in
        pull) _gitmux_reply "--default --from --reset -y --yes -n --dry-run -r --repo -d --depth" "$cur" ;;
        push) _gitmux_reply "-y --yes -n --dry-run -r --repo -d --depth" "$cur" ;;
    esac
}

_gitmux() {
    local cur=${COMP_WORDS[COMP_CWORD]}
    local -a scope=() repos=()
    local i=1 w after_dashes=""

    # Read gitmux's own options, up to where the git command starts.
    while (( i < COMP_CWORD )); do
        w=${COMP_WORDS[i]}
        case $w in
            -r|--repo|-d|--depth|--completion)
                if (( i + 1 == COMP_CWORD )); then
                    case $w in
                        -r|--repo) _gitmux_reply "$(_gitmux_run "${scope[@]}" --list-repos 2>/dev/null)" "$cur" ;;
                        --completion) _gitmux_reply "bash" "$cur" ;;
                    esac
                    return 0
                fi
                case $w in
                    -r|--repo) repos+=(-r "${COMP_WORDS[i+1]}") ;;
                    -d|--depth) scope+=(-d "${COMP_WORDS[i+1]}") ;;
                esac
                (( i += 2 )) ;;
            --include-current) scope+=("$w"); (( i++ )) ;;
            --) after_dashes=1; (( i++ )); break ;;
            -*) (( i++ )) ;;
            *) break ;;
        esac
    done

    if (( i == COMP_CWORD )) && [[ -z $after_dashes && $cur == -* ]]; then
        _gitmux_reply "-r --repo -d --depth --include-current -p --parallel -s --sequential --list-repos --list-paths --completion -h --help -V --version --" "$cur"
        return 0
    fi

    if [[ -z $after_dashes && ${COMP_WORDS[i]} == sync ]] && (( i < COMP_CWORD )); then
        _gitmux_complete_sync "$i"
        return 0
    fi

    local -a paths=()
    mapfile -t paths < <(_gitmux_run "${scope[@]}" "${repos[@]}" --list-paths 2>/dev/null)
    (( ${#paths[@]} )) && _gitmux_load_git_completion || return 0

    # Rewrite the line, up to the cursor, as `git -C <first repo> <git command>`.
    local line=${COMP_LINE:0:COMP_POINT} j
    for (( j = 0; j < i; j++ )); do
        line=${line#"${line%%[![:space:]]*}"}
        line=${line:${#COMP_WORDS[j]}}
    done
    local -a new_words=(git -C "${paths[0]}" "${COMP_WORDS[@]:i:COMP_CWORD-i+1}")
    local new_cword=$(( COMP_CWORD - i + 3 ))
    local new_line="git -C ${paths[0]}$line"

    local -a COMP_WORDS=("${new_words[@]}")
    local COMP_CWORD=$new_cword COMP_LINE=$new_line COMP_POINT=${#new_line}

    # With several repositories, answer git's queries from all of them.
    local saved_git_fn=""
    if (( ${#paths[@]} > 1 )); then
        saved_git_fn=$(declare -f __git)
        _gitmux_scope=("${scope[@]}" "${repos[@]}")
        __git() { _gitmux_run "${_gitmux_scope[@]}" --complete-git -- "$@" 2>/dev/null; }
    fi
    __git_func_wrap __git_main
    [[ -n $saved_git_fn ]] && eval "$saved_git_fn"
    # gitmux's own command, next to git's.
    if (( new_cword == 3 )) && [[ -z $after_dashes && sync == "${new_words[3]}"* ]]; then
        COMPREPLY+=("sync ")
    fi
    return 0
}

complete -o bashdefault -o default -o nospace -F _gitmux gitmux 2>/dev/null \
    || complete -o default -o nospace -F _gitmux gitmux
"#;
