import Head from "next/head";

import { IdeasSection } from "@/sections/IdeasSection";

export default function IdeasPage() {
  return (
    <>
      <Head>
        <title>Ideas · Self Study</title>
      </Head>
      <IdeasSection />
    </>
  );
}
