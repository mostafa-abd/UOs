const open = () => chrome.tabs.create({ url: 'page.html' });
chrome.runtime.onInstalled.addListener(open);
chrome.action.onClicked.addListener(open);
