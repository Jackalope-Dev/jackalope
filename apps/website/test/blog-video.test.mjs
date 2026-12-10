import assert from 'node:assert/strict';
import { test } from 'node:test';
import { youtubeId } from '../src/blog-video.ts';

test('youtubeId reads the id from watch, short, shorts and embed URLs', () => {
  for (const href of [
    'https://www.youtube.com/watch?v=dQw4w9WgXcQ',
    'https://youtube.com/watch?feature=share&v=dQw4w9WgXcQ&t=30s',
    'https://m.youtube.com/watch?v=dQw4w9WgXcQ',
    'https://youtu.be/dQw4w9WgXcQ?si=abc',
    'https://www.youtube.com/shorts/dQw4w9WgXcQ',
    'https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ',
  ])
    assert.equal(youtubeId(href), 'dQw4w9WgXcQ', href);
});

test('youtubeId rejects links that are not one YouTube video', () => {
  for (const href of [
    'https://www.youtube.com/@example',
    'https://www.youtube.com/playlist?list=PL123',
    'https://www.youtube.com/watch?v=short',
    'https://www.youtube.com/watch?v=dQw4w9WgXcQ"onload="x',
    'https://youtube.com.evil.test/watch?v=dQw4w9WgXcQ',
    'https://example.test/watch?v=dQw4w9WgXcQ',
    'javascript:alert(1)',
    '/blog/',
    '',
  ])
    assert.equal(youtubeId(href), undefined, href);
});
