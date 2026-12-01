# Turbine's shell integration for zsh (its .zshrc, ZDOTDIR pointed here):
# yours first, then each prompt and how the command before it ended are
# marked (OSC 133).
__turbine_zd=$ZDOTDIR
ZDOTDIR=${TURBINE_USER_ZDOTDIR:-$HOME}
[[ -r $ZDOTDIR/.zshrc ]] && . $ZDOTDIR/.zshrc
ZDOTDIR=$__turbine_zd
if [[ -z ${TURBINE_SHELL_INTEGRATION-} ]]; then
    TURBINE_SHELL_INTEGRATION=1
    __turbine_precmd() {
        local s=$?
        [[ -n ${__turbine_running-} ]] && printf '\e]133;D;%s\a' $s
        __turbine_running=
        printf '\e]133;A\a'
    }
    __turbine_preexec() { __turbine_running=1; printf '\e]133;C\a'; }
    precmd_functions=(__turbine_precmd $precmd_functions)
    preexec_functions+=(__turbine_preexec)
fi
