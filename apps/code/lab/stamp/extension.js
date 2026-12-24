exports.activate = () => require('fs').writeFileSync('/tmp/stamp', String(Date.now()));
