# Turbine's shell integration for zsh: your own __FILE__ read in its place.
__turbine_zd=$ZDOTDIR
ZDOTDIR=${TURBINE_USER_ZDOTDIR:-$HOME}
[[ -r $ZDOTDIR/__FILE__ ]] && . $ZDOTDIR/__FILE__
ZDOTDIR=$__turbine_zd
