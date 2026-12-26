/* global chrome */
// Shows the page once after it was added, and whenever its button is clicked. It does nothing else.
const show = () => chrome.tabs.create({ url: 'page.html' });
chrome.runtime.onInstalled.addListener(({ reason }) => reason === 'install' && show());
chrome.action.onClicked.addListener(show);
