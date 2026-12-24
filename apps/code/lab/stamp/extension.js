exports.activate = () => require('fs').writeFileSync('/home/user/stamp', String(Date.now()));
