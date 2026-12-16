import Head from "next/head";

import { JournalSection } from "@/sections/JournalSection";

export default function JournalPage() {
  return (
    <>
      <Head>
        <title>Journal · Self Study</title>
      </Head>
      <JournalSection />
    </>
  );
}
