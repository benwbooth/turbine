# Turbine's shell integration for bash: each prompt and how the command
# before it ended are marked (OSC 133), so Turbine can show them beside the
# terminal and jump between commands. Bash runs this instead of its own
# startup files, so it reads them first, as it would have.
if [[ "${TURBINE_LOGIN-}" == 1 ]]; then
    [[ -r /etc/profile ]] && . /etc/profile
    for __turbine_f in ~/.bash_profile ~/.bash_login ~/.profile; do
        if [[ -r "$__turbine_f" ]]; then . "$__turbine_f"; break; fi
    done
    unset __turbine_f
else
    [[ -r ~/.bashrc ]] && . ~/.bashrc
fi
unset TURBINE_LOGIN
if [[ -z "${TURBINE_SHELL_INTEGRATION-}" ]]; then
    TURBINE_SHELL_INTEGRATION=1
    # (A command ran when history moved on since the last prompt: its exit
    # code, then the new prompt's mark. No DEBUG trap: yours stays yours.)
    __turbine_prompt() {
        local s=$? h
        h=$(HISTTIMEFORMAT= builtin history 1)
        if [[ -n "${__turbine_seen-}" && "$h" != "$__turbine_seen" ]]; then
            printf '\e]133;D;%s\a' "$s"
        fi
        __turbine_seen=${h:-none}
        printf '\e]133;A\a'
        return $s
    }
    if [[ "$(declare -p PROMPT_COMMAND 2>/dev/null)" == "declare -a"* ]]; then
        PROMPT_COMMAND=(__turbine_prompt "${PROMPT_COMMAND[@]}")
    else
        PROMPT_COMMAND="__turbine_prompt${PROMPT_COMMAND:+; $PROMPT_COMMAND}"
    fi
fi
