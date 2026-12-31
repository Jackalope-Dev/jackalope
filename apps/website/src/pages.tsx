import { AccessPage } from './Access';
import { BenchmarksPage } from './Benchmarks';
import { DownloadPage } from './Download';
import { FeedbackPage } from './Feedback';
import { JournalPage } from './Journal';
import { KnowledgebasePage } from './Knowledgebase';
import { LegalPage } from './Legal';
import { MarketingPage } from './MarketingPage';
import { marketingPages } from './marketing-content';
import { RoadmapPage } from './Roadmap';
import { TourPage } from './TourPage';
import { WaitlistPage } from './Waitlist';
import './knowledge.css';

export interface PagesProps {
  path: string;
  dark: boolean;
}

/** Every page but the home page, which the entry bundle renders itself. */
export function Pages({ path, dark }: PagesProps) {
  const marketingPage = marketingPages.find((page) => page.path === path);
  if (path === '/tour/') return <TourPage dark={dark} />;
  if (path === '/download/') return <DownloadPage />;
  if (path === '/feedback/') return <FeedbackPage />;
  if (path === '/waitlist/') return <WaitlistPage />;
  if (path === '/access/') return <AccessPage />;
  if (path.startsWith('/knowledge/')) return <KnowledgebasePage path={path} dark={dark} />;
  if (path === '/privacy/' || path === '/terms/')
    return <LegalPage kind={path === '/privacy/' ? 'privacy' : 'terms'} />;
  if (path === '/roadmap/') return <RoadmapPage />;
  if (path === '/benchmarks/') return <BenchmarksPage />;
  if (marketingPage) return <MarketingPage page={marketingPage} dark={dark} />;
  return <JournalPage path={path} />;
}
