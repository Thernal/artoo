// The relay between Artoo and the project's private reports (Desktop #118): it takes a report
// from the app, checks it, counts it against the day's limits, and files it as an issue in the
// intake repository as the GitHub App — or, when the same problem is already open there, as a
// comment on it. Artoo holds no key; this is the only place one is.
//
// POST /v1/report              → { id }           (400 not a report, 413 too large, 429 too many, 503 closed)
// GET  /v1/report/<id>?install → { state, url, answers }   (only for the installation that sent it)
// POST /v1/report/<id>/answer  → { ok }           ({ install, body }: an answer to the team, a comment on its issue)

import { LIMITS, again, answers, check, fromReporter, issue, reportId, state } from './report.js';
import { GitHub } from './github.js';

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    try {
      if (request.method === 'POST' && url.pathname === '/v1/report') return await receive(request, env);
      const found = url.pathname.match(/^\/v1\/report\/(R-[0-9A-F]{6})$/);
      if (request.method === 'GET' && found) {
        return await status(found[1], url.searchParams.get('install') || '', env);
      }
      const answering = url.pathname.match(/^\/v1\/report\/(R-[0-9A-F]{6})\/answer$/);
      if (request.method === 'POST' && answering) return await answer(answering[1], request, env);
      if (request.method === 'GET' && url.pathname === '/') return json({ open: env.OPEN !== '0' });
      return json({ error: 'Nothing here' }, 404);
    } catch (e) {
      console.error(e);
      return json({ error: 'The reports could not take it now' }, 502);
    }
  },
};

function json(value, status = 200) {
  return new Response(JSON.stringify(value), {
    status,
    headers: { 'Content-Type': 'application/json' },
  });
}

async function receive(request, env) {
  // The kill switch: OPEN = "0" in wrangler.toml, or as a secret.
  if (env.OPEN === '0') return json({ error: 'The reports are closed for now' }, 503);
  if (Number(request.headers.get('Content-Length') || 0) > LIMITS.picture + LIMITS.body + 20_000) {
    return json({ error: 'The report is too large' }, 413);
  }
  let payload;
  try {
    payload = await request.json();
  } catch {
    return json({ error: 'Not a report' }, 400);
  }
  const checked = check(payload);
  if (!checked.ok) return json({ error: checked.error }, 400);
  const report = checked.report;

  const kv = env.REPORTS;
  const day = new Date().toISOString().slice(0, 10);
  const address = request.headers.get('CF-Connecting-IP') || 'unknown';
  const counts = [
    [`rate:i:${report.install}:${day}`, LIMITS.perInstall],
    [`rate:a:${address}:${day}`, LIMITS.perAddress],
    [`rate:all:${day}`, Number(env.DAILY_CAP || 100)],
  ];
  const now = [];
  for (const [key, most] of counts) {
    const n = Number((await kv.get(key)) || 0);
    if (n >= most) return json({ error: 'Too many reports today' }, 429);
    now.push(n);
  }
  for (const [i, [key]] of counts.entries()) {
    await kv.put(key, String(now[i] + 1), { expirationTtl: 2 * 86_400 });
  }

  const gh = new GitHub(env, kv);
  const id = reportId();
  // The same problem again, while the first is open in the intake: a comment on it.
  if (report.fingerprint) {
    const first = await kv.get(`fp:${report.fingerprint}`);
    const open = first && (await gh.getIssue(first).catch(() => null));
    if (open && state(open, env.REPO).state === 'received') {
      await gh.comment(first, again(report, id));
      await kv.put(`id:${id}`, JSON.stringify({ issue: Number(first), install: report.install }));
      return json({ id });
    }
  }
  let picture = null;
  if (report.picture) {
    await gh.putPicture(id, report.picture);
    picture = `https://github.com/${env.REPO}/blob/main/attachments/${id}.png?raw=true`;
  }
  const made = await gh.createIssue(issue(report, id, picture));
  await kv.put(`id:${id}`, JSON.stringify({ issue: made.number, install: report.install }));
  if (report.fingerprint) {
    await kv.put(`fp:${report.fingerprint}`, String(made.number), { expirationTtl: 30 * 86_400 });
  }
  return json({ id });
}

async function status(id, install, env) {
  const kept = await env.REPORTS.get(`id:${id}`, 'json');
  if (!kept || kept.install !== install) return json({ error: 'No such report' }, 404);
  const gh = new GitHub(env, env.REPORTS);
  const found = await gh.getIssue(kept.issue);
  // The thread: a failed read of it still says the state.
  const comments = await gh.comments(kept.issue).catch(() => []);
  return json({ ...state(found, env.REPO), answers: answers(comments, install) });
}

/** The reporter's answer to the team: a comment on its issue, from the installation that sent it only. */
async function answer(id, request, env) {
  if (env.OPEN === '0') return json({ error: 'The reports are closed for now' }, 503);
  let payload;
  try {
    payload = await request.json();
  } catch {
    return json({ error: 'Not an answer' }, 400);
  }
  const install = typeof payload.install === 'string' ? payload.install : '';
  const body = typeof payload.body === 'string' ? payload.body.trim() : '';
  if (!body) return json({ error: 'The answer is empty' }, 400);
  if (body.length > LIMITS.answer) return json({ error: 'The answer is too long' }, 413);
  const kv = env.REPORTS;
  const kept = await kv.get(`id:${id}`, 'json');
  if (!kept || !install || kept.install !== install) return json({ error: 'No such report' }, 404);
  const day = new Date().toISOString().slice(0, 10);
  const key = `rate:ans:${install}:${day}`;
  const n = Number((await kv.get(key)) || 0);
  if (n >= LIMITS.answersPerInstall) return json({ error: 'Too many answers today' }, 429);
  await kv.put(key, String(n + 1), { expirationTtl: 2 * 86_400 });
  await new GitHub(env, kv).comment(kept.issue, fromReporter(install, body));
  return json({ ok: true });
}
