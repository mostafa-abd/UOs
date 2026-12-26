/**
 * Runs in a browser while Universal OS moves bookmarks and history. It is there only for that short
 * time and is taken out again. It has no right to see cookies or pages.
 */
/* global chrome */
/* eslint-disable no-unused-vars -- called from system/src/moving/browsers.rs */

/** Everything that can be moved: the tree of bookmarks, and each address that was visited. */
async function uosRead() {
  const [bookmarks, history] = await Promise.all([
    chrome.bookmarks.getTree(),
    chrome.history.search({ text: '', startTime: 0, maxResults: 100000 }),
  ]);
  const visits = history.map(({ url, title, lastVisitTime }) => ({ url, title, lastVisitTime }));
  return { bookmarks, history: visits };
}

/** Adds what is missing. A bookmark that is already in its folder is not added twice. */
async function uosAddBookmarks(roots) {
  const count = { added: 0, there: 0, refused: 0 };
  const key = ({ title, url }) => JSON.stringify([title ?? '', url ?? null]);
  async function add(nodes, parentId) {
    const own = new Map((await chrome.bookmarks.getChildren(parentId)).map((n) => [key(n), n]));
    for (const node of nodes) {
      const isFolder = !node.url;
      let there = own.get(key(node));
      if (there) count.there += isFolder ? 0 : 1;
      else
        try {
          there = await chrome.bookmarks.create({ parentId, title: node.title, url: node.url });
          own.set(key(node), there);
          count.added += isFolder ? 0 : 1;
        } catch {
          count.refused += 1;
        }
      if (isFolder && there) await add(node.children ?? [], there.id);
    }
  }
  // The first root is the bar, and all others go to the folder beside it, as every Chromium has them.
  const [{ children: own }] = await chrome.bookmarks.getTree();
  for (const [at, root] of roots.entries()) await add(root, own[Math.min(at, 1)].id);
  return count;
}

/** Oldest first, so that the newest is on top again. The browser writes down the time of now. */
async function uosAddHistory(visits) {
  let added = 0;
  for (const { url } of visits)
    try {
      if ((await chrome.history.getVisits({ url })).length) continue;
      await chrome.history.addUrl({ url });
      added += 1;
    } catch {
      // An address that this browser does not know.
    }
  return added;
}
